//! Game jam routes that carry whole files.
//!
//! - `POST /api/jams/:id/entry`            — hand in the team's game (multipart:
//!   `title`, `description`, `url`, `file`); back to the jam page.
//! - `POST /api/jams/:id/uploads?size=`    — start sending a game in pieces; answers its id.
//! - `PUT  /api/jams/:id/uploads/:upload?offset=` — one piece; answers the size
//!   received so far. The form then names the upload instead of carrying the file:
//!   the host cuts any request after five minutes, too short for a large game.
//! - `GET  /api/jams/entries/:team/file`   — download a game, for members.
//! - `GET  /api/jams/jury/:token/:team`    — the same for a special juror, who has no
//!   account: their private link is the key.
//! - `POST /api/jams/:id/support`          — add or replace the slides the jam is
//!   presented with (multipart: `file`), for the Bureau; back to the jam page.
//! - `GET  /api/jams/:id/support`          — download them, for members. Before the
//!   start only the Bureau can: slides often give the theme away.
//!
//! Everything else (teams, votes, results) is a server function.

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post, put},
    Router,
};
use gamecloud_shared::{jams::Phase, roles::Action};
use uuid::Uuid;

use crate::{
    db::queries::{
        jams::{self, Support},
        users,
    },
    error::{WebError, WebResult},
    middleware::auth::CurrentUser,
    services::uploads,
    state::AppState,
};

/// The jam routes.
pub fn router() -> Router<AppState> {
    Router::new()
        // The upload streams to disk and enforces its own 500 MB cap.
        .route("/{id}/entry", post(submit).layer(DefaultBodyLimit::disable()))
        .route("/entries/{team}/file", get(download))
        .route("/{id}/uploads", post(start_upload))
        .route("/{id}/uploads/{upload}", put(receive_piece))
        .route("/jury/{token}/{team}", get(jury_download))
        .route("/{id}/support", get(support).post(add_support).layer(DefaultBodyLimit::disable()))
}

fn dir(state: &AppState) -> std::path::PathBuf {
    state.config().shares_dir.join("jams")
}

/// `ENOSPC`: the disk is full.
const NO_SPACE: i32 = 28;

/// Where a game being sent in pieces waits. One file per member and upload,
/// so nobody can write to, or hand in, somebody else's.
fn pieces(state: &AppState) -> std::path::PathBuf {
    dir(state).join("envois")
}

fn piece_path(state: &AppState, user: Uuid, upload: Uuid) -> std::path::PathBuf {
    pieces(state).join(format!("{user}_{upload}"))
}

/// An answer the upload script shows as it is.
fn say(status: StatusCode, message: &str) -> Response {
    (status, message.to_string()).into_response()
}

fn piece_error(e: WebError) -> Response {
    match e {
        WebError::Validation(m) => say(StatusCode::UNPROCESSABLE_ENTITY, &m),
        WebError::Unauthorized => say(StatusCode::UNAUTHORIZED, "Connecte-toi d'abord, puis recommence."),
        WebError::NotFound => say(StatusCode::NOT_FOUND, "Cet envoi n'existe plus. Recommence."),
        other => {
            tracing::error!(error = ?other, "jam piece failed");
            say(StatusCode::INTERNAL_SERVER_ERROR, "")
        }
    }
}

#[derive(serde::Deserialize)]
struct UploadStart {
    size: u64,
}

async fn start_upload(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
    Path(id): Path<Uuid>,
    Query(start): Query<UploadStart>,
) -> Response {
    let result = async {
        let user = user.ok_or(WebError::Unauthorized)?;
        if start.size == 0 || start.size > uploads::MAX_UPLOAD_BYTES {
            return Err(WebError::Validation("fichier vide ou trop volumineux (500 Mo maximum)".into()));
        }
        // Refused now rather than once the whole file has been sent.
        jams::may_submit(state.pool(), id, user.id).await?;
        let dir = pieces(&state);
        tokio::fs::create_dir_all(&dir).await.map_err(io_error)?;
        discard_pieces(&dir, user.id).await;
        let upload = Uuid::new_v4();
        tokio::fs::File::create(piece_path(&state, user.id, upload)).await.map_err(io_error)?;
        Ok(upload)
    }
    .await;
    match result {
        Ok(upload) => say(StatusCode::OK, &upload.to_string()),
        Err(e) => piece_error(e),
    }
}

#[allow(clippy::needless_pass_by_value)] // `map_err` hands it over by value
fn io_error(e: std::io::Error) -> WebError {
    WebError::Internal(anyhow::anyhow!("jam pieces: {e}"))
}

/// Remove this member's earlier upload, and any left behind for a day.
async fn discard_pieces(dir: &std::path::Path, user: Uuid) {
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else { return };
    let mine = format!("{user}_");
    while let Ok(Some(entry)) = entries.next_entry().await {
        let stale = match entry.metadata().await.and_then(|m| m.modified()) {
            Ok(at) => at.elapsed().is_ok_and(|age| age.as_secs() > 86_400),
            Err(_) => false,
        };
        if stale || entry.file_name().to_string_lossy().starts_with(&mine) {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
}

#[derive(serde::Deserialize)]
struct PieceAt {
    offset: u64,
}

/// Write one piece where it belongs. Sending the same piece twice is harmless,
/// so the script can retry when it did not get the answer.
async fn receive_piece(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
    Path((_, upload)): Path<(Uuid, Uuid)>,
    Query(PieceAt { offset }): Query<PieceAt>,
    body: Bytes,
) -> Response {
    use tokio::io::{AsyncSeekExt, AsyncWriteExt};

    let Some(user) = user else { return piece_error(WebError::Unauthorized) };
    let Ok(mut file) = tokio::fs::OpenOptions::new().write(true).open(piece_path(&state, user.id, upload)).await else {
        return piece_error(WebError::NotFound);
    };
    let had = match file.metadata().await {
        Ok(m) => m.len(),
        Err(e) => return piece_error(io_error(e)),
    };
    if offset > had {
        return say(StatusCode::CONFLICT, &had.to_string());
    }
    let end = offset + body.len() as u64;
    if end > uploads::MAX_UPLOAD_BYTES {
        return piece_error(WebError::Validation("fichier trop volumineux (500 Mo maximum)".into()));
    }
    let written = async {
        file.seek(std::io::SeekFrom::Start(offset)).await?;
        file.write_all(&body).await?;
        file.flush().await
    }
    .await;
    if let Err(e) = written {
        // Drop the half-written piece: what remains is whole pieces only.
        let _ = file.set_len(had).await;
        if e.raw_os_error() == Some(NO_SPACE) {
            tracing::error!("no space left for jam entries");
            return say(StatusCode::INSUFFICIENT_STORAGE, "Le site n'a plus assez de place. Mets ton jeu sur itch.io et rends le lien, sans fichier.");
        }
        return piece_error(io_error(e));
    }
    say(StatusCode::OK, &had.max(end).to_string())
}

fn back(jam: Uuid, done: &str, result: WebResult<()>) -> Response {
    match result {
        Ok(()) => Redirect::to(&format!("/jams/{jam}?ok={done}")).into_response(),
        Err(e) => {
            let message = match e {
                WebError::Validation(m) => m,
                WebError::Forbidden => "réservé au Bureau".into(),
                WebError::Unauthorized => "connecte-toi d'abord".into(),
                WebError::NotFound => "jam introuvable".into(),
                other => {
                    tracing::error!(error = ?other, "jam upload failed");
                    "l'envoi a échoué, réessaie dans un instant".into()
                }
            };
            let query = serde_urlencoded::to_string([("erreur", message)]).unwrap_or_default();
            Redirect::to(&format!("/jams/{jam}?{query}")).into_response()
        }
    }
}

// Taken by value because `map_err` hands the error over by value.
#[allow(clippy::needless_pass_by_value)]
fn unreadable(e: axum::extract::multipart::MultipartError) -> WebError {
    WebError::Validation(format!("formulaire illisible : {e}"))
}

async fn submit(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
    Path(id): Path<Uuid>,
    multipart: Multipart,
) -> Response {
    let result = async {
        let user = user.ok_or(WebError::Unauthorized)?;
        receive(&state, id, user.id, multipart).await
    }
    .await;
    back(id, "rendu", result)
}

async fn receive(state: &AppState, jam_id: Uuid, user_id: Uuid, mut multipart: Multipart) -> WebResult<()> {
    let dir = dir(state);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| WebError::Internal(anyhow::anyhow!("jam dir: {e}")))?;

    let mut entry = jams::NewEntry::default();
    let (mut upload, mut upload_name, mut upload_size) = (None, String::new(), String::new());
    let read: WebResult<()> = async {
        while let Some(mut field) = multipart.next_field().await.map_err(unreadable)? {
            match field.name().unwrap_or_default() {
                "title" => entry.title = field.text().await.map_err(unreadable)?,
                "description" => entry.description = Some(field.text().await.map_err(unreadable)?),
                "url" => entry.url = Some(field.text().await.map_err(unreadable)?),
                "upload" => upload = Uuid::parse_str(&field.text().await.map_err(unreadable)?).ok(),
                "upload_name" => upload_name = field.text().await.map_err(unreadable)?,
                "upload_size" => upload_size = field.text().await.map_err(unreadable)?,
                "file" => {
                    let Some(name) = field.file_name().filter(|n| !n.is_empty()).map(uploads::clean_filename) else {
                        continue;
                    };
                    let stored = Uuid::new_v4().to_string();
                    let written = uploads::stream_to_file(&mut field, &dir.join(&stored)).await?;
                    if written.size == 0 {
                        let _ = tokio::fs::remove_file(dir.join(&stored)).await;
                        continue;
                    }
                    entry.file = Some((name, i64::try_from(written.size).unwrap_or(i64::MAX), written.checksum, stored));
                }
                _ => {}
            }
        }
        // Sent in pieces beforehand: take the file it made.
        if let Some(upload) = upload {
            let path = piece_path(state, user_id, upload);
            let written = uploads::measure(&path).await?;
            if written.size == 0 || written.size.to_string() != upload_size {
                return Err(WebError::Validation("le fichier n'est pas arrivé en entier, réessaie".into()));
            }
            let stored = Uuid::new_v4().to_string();
            tokio::fs::rename(&path, dir.join(&stored)).await.map_err(io_error)?;
            entry.file = Some((
                uploads::clean_filename(&upload_name),
                i64::try_from(written.size).unwrap_or(i64::MAX),
                written.checksum,
                stored,
            ));
        }
        Ok(())
    }
    .await;

    let recorded = match read {
        Ok(()) => jams::submit(state.pool(), jam_id, user_id, &entry).await,
        Err(e) => Err(e),
    };
    match recorded {
        Ok(replaced) => {
            if let Some(old) = replaced {
                let _ = tokio::fs::remove_file(dir.join(old)).await;
            }
            Ok(())
        }
        Err(e) => {
            if let Some((_, _, _, stored)) = &entry.file {
                let stored = dir.join(stored);
                // Sent in pieces: kept, so correcting the form does not resend it.
                let _ = match upload {
                    Some(upload) => tokio::fs::rename(stored, piece_path(state, user_id, upload)).await,
                    None => tokio::fs::remove_file(stored).await,
                };
            }
            Err(e)
        }
    }
}

async fn download(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
    Path(team): Path<Uuid>,
) -> WebResult<Response> {
    let Some(user) = user else {
        return Ok(Redirect::to("/api/auth/login").into_response());
    };
    if !users::is_member(state.pool(), user.id).await? {
        return Err(WebError::Forbidden);
    }
    let (stored, filename, size) = jams::entry_file(state.pool(), team).await?;
    send(&state, &stored, &filename, size).await
}

/// A game, for a confirmed juror of its jam, once submissions are closed.
async fn jury_download(
    State(state): State<AppState>,
    Path((token, team)): Path<(String, Uuid)>,
) -> WebResult<Response> {
    let juror = jams::juror_by_token(state.pool(), &token).await?;
    let jam = jams::find(state.pool(), juror.jam_id).await?;
    let closed = !matches!(jam.phase(chrono::Utc::now()), Phase::Registration | Phase::Running);
    if juror.accepted_at.is_none() || !closed {
        return Err(WebError::Forbidden);
    }
    if !jams::teams(state.pool(), jam.id).await?.iter().any(|t| t.id == team) {
        return Err(WebError::NotFound);
    }
    let (stored, filename, size) = jams::entry_file(state.pool(), team).await?;
    send(&state, &stored, &filename, size).await
}

async fn is_bureau(state: &AppState, user: Uuid) -> WebResult<bool> {
    Ok(users::load_authority(state.pool(), user).await?.can(Action::AccessAdminPanel))
}

async fn add_support(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
    Path(id): Path<Uuid>,
    multipart: Multipart,
) -> Response {
    let result = async {
        let user = user.ok_or(WebError::Unauthorized)?;
        if !is_bureau(&state, user.id).await? {
            return Err(WebError::Forbidden);
        }
        receive_support(&state, id, user.id, multipart).await
    }
    .await;
    back(id, "support", result)
}

async fn receive_support(state: &AppState, jam_id: Uuid, by: Uuid, mut multipart: Multipart) -> WebResult<()> {
    let dir = dir(state);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| WebError::Internal(anyhow::anyhow!("jam dir: {e}")))?;
    while let Some(mut field) = multipart.next_field().await.map_err(unreadable)? {
        if field.name() != Some("file") {
            continue;
        }
        let Some(filename) = field.file_name().filter(|n| !n.is_empty()).map(uploads::clean_filename) else {
            break;
        };
        // Before writing anything: a game sent here by mistake can weigh 500 MB.
        if !jams::is_support_file(&filename) {
            return Err(WebError::Validation("le support doit être un fichier PowerPoint, ODP ou PDF".into()));
        }
        let storage_name = Uuid::new_v4().to_string();
        let path = dir.join(&storage_name);
        let written = uploads::stream_to_file(&mut field, &path).await?;
        let recorded = if written.size == 0 {
            Err(WebError::Validation("ce fichier est vide".into()))
        } else {
            let new = Support {
                filename,
                size_bytes: i64::try_from(written.size).unwrap_or(i64::MAX),
                checksum: written.checksum,
                storage_name,
            };
            jams::set_support(state.pool(), jam_id, by, &new).await
        };
        return match recorded {
            Ok(replaced) => {
                if let Some(old) = replaced {
                    let _ = tokio::fs::remove_file(dir.join(old)).await;
                }
                Ok(())
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(path).await;
                Err(e)
            }
        };
    }
    Err(WebError::Validation("choisis un fichier à envoyer".into()))
}

async fn support(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
    Path(id): Path<Uuid>,
) -> WebResult<Response> {
    let Some(user) = user else {
        return Ok(Redirect::to("/api/auth/login").into_response());
    };
    if !is_bureau(&state, user.id).await? {
        if !users::is_member(state.pool(), user.id).await? {
            return Err(WebError::Forbidden);
        }
        let jam = jams::find(state.pool(), id).await?;
        if !jam.phase(chrono::Utc::now()).theme_revealed() {
            return Err(WebError::Forbidden);
        }
    }
    let file = jams::support(state.pool(), id).await?.ok_or(WebError::NotFound)?;
    send(&state, &file.storage_name, &file.filename, file.size_bytes).await
}

/// A stored file, as a download.
async fn send(state: &AppState, stored: &str, filename: &str, size: i64) -> WebResult<Response> {
    let stored = Uuid::parse_str(stored).map_err(|_| WebError::NotFound)?;
    let handle = tokio::fs::File::open(dir(state).join(stored.to_string()))
        .await
        .map_err(|_| WebError::NotFound)?;
    let body = axum::body::Body::from_stream(tokio_util::io::ReaderStream::new(handle));
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (header::CONTENT_DISPOSITION, uploads::attachment_header(filename)),
            (header::CONTENT_LENGTH, size.to_string()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        body,
    )
        .into_response())
}
