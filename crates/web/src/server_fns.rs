//! Leptos server functions.
//!
//! These are the bridge between the pages and the database. Each one
//! compiles twice: on the server it runs the body, in the browser it
//! becomes a typed RPC stub. That is why every return type is a plain
//! owned view model from [`crate::api`].
//!
//! Reads live here; writes that a browser form can express (email, OTP)
//! stay as plain Axum endpoints so the onboarding flow keeps working
//! with JavaScript disabled.

// `#[server]` expands each function's arguments into a generated request
// struct whose fields it does not document. The crate denies missing docs,
// so the lint is relaxed for this module only — every function below still
// carries its own doc comment.
#![allow(missing_docs)]
// Each function body is a `#[cfg(ssr)]` block followed by a
// `#[cfg(not(ssr))]` fallback. Exactly one survives compilation, but the
// parser sees both, so the server block has to `return` rather than fall
// out as a tail expression.
#![allow(clippy::needless_return)]

use leptos::prelude::*;

// Types that appear in the function signatures, so both targets need them.
use crate::api::{
    AuditLine, CalendarEvent, CalendarRights, DirectoryEntry, EventAttendee, EventDraft, FileItem, LeaderboardView, MeView, ProjectCard,
    ProjectDetailView, QrTicket, KumoChatView, QuestItem, ResourceItem, ReviewItem, SharesView, SheetView, SubmissionItem, TestsView, TrackBoard,
    TrackOption, ApplicationItem, ApplicationView, TestItem, InvolvementBoard, InvolvementView, JamView, JamsView,
};

// Types only constructed inside the server bodies.
#[cfg(feature = "ssr")]
use crate::api::{
    AttendanceEntry, BadgeItem, ChatMessage, ContributorItem, LeaderboardEntry, HandedInWork, ProjectRights, ShareItem, TrackView,
    VerdictItem, XpEntry,
};

// ---------------------------------------------------------------------------
// Server-only helpers
// ---------------------------------------------------------------------------

/// Resolve the signed-in member from the request cookie.
///
/// Lives behind `ssr` because it touches the Axum request parts that
/// `leptos_routes_with_context` injects.
#[cfg(feature = "ssr")]
mod ctx {
    use leptos::prelude::use_context;
    use uuid::Uuid;

    use crate::{middleware::auth::ACCESS_COOKIE, services::jwt, state::AppState};

    /// The app state, if this call is running inside a request.
    pub fn state() -> Option<AppState> {
        use_context::<AppState>()
    }

    /// The caller's access-token claims, if they present a valid cookie.
    ///
    /// Signature and expiry only — revocation is checked against the
    /// member row by [`current_user_id`], which has to load it anyway.
    fn access_claims(state: &AppState) -> Option<jwt::AccessClaims> {
        let parts = use_context::<axum::http::request::Parts>()?;
        let header = parts.headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
        let prefix = format!("{ACCESS_COOKIE}=");
        let token = header
            .split(';')
            .map(str::trim)
            .find_map(|kv| kv.strip_prefix(prefix.as_str()))?;
        jwt::verify_access_claims(&state.config().jwt_secret, token).ok()
    }

    /// The caller's member id, if their session is valid *and* live.
    ///
    /// The revocation check matters here as much as in the REST
    /// extractor: without it, a signed-out member's profile page would
    /// keep rendering their data server-side.
    pub async fn current_user_id(state: &AppState) -> Option<Uuid> {
        let claims = access_claims(state)?;
        let record = crate::db::queries::users::find_by_id(state.pool(), claims.sub)
            .await
            .ok()??;
        jwt::is_session_live(claims.iat, record.sessions_valid_from).then_some(claims.sub)
    }

    /// A cookie from the current request.
    pub fn cookie(name: &str) -> Option<String> {
        let parts = use_context::<axum::http::request::Parts>()?;
        let header = parts.headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
        let prefix = format!("{name}=");
        header
            .split(';')
            .map(str::trim)
            .find_map(|kv| kv.strip_prefix(prefix.as_str()))
            .map(str::to_string)
    }

    /// Format a timestamp the way the UI shows it.
    pub fn stamp(at: chrono::DateTime<chrono::Utc>) -> String {
        gamecloud_shared::clock::local(at).format("%d/%m/%Y %H:%M").to_string()
    }

    /// Whether an account is a registered member: it exists and its
    /// Epitech address is verified. A database error reads as "no", so a
    /// hiccup hides members-only data rather than showing it.
    pub async fn is_registered(state: &AppState, id: Option<Uuid>) -> bool {
        let Some(id) = id else {
            return false;
        };
        // Membership is being on the Discord server, not a verified
        // mailbox; `users::is_member` is the one place that decides it.
        crate::db::queries::users::is_member(state.pool(), id)
            .await
            .unwrap_or(false)
    }

    /// The platform account of the member a Bureau form names.
    ///
    /// Accepts a Discord handle (with or without `@`), a display name or
    /// a snowflake. Somebody on the server who has never opened the
    /// platform gets their account created here, so the Bureau can
    /// appoint anybody in the association rather than only the minority
    /// who happen to have signed in already.
    pub async fn resolve_member(state: &AppState, reference: &str) -> Result<Uuid, String> {
        let wanted = reference.trim().trim_start_matches('@').trim();
        if wanted.is_empty() {
            return Err("indique un membre".into());
        }
        let pool = state.pool();
        if let Ok(Some(u)) = crate::db::queries::users::find_by_discord_id(pool, wanted).await {
            return Ok(u.id);
        }
        if let Ok(Some(id)) = crate::db::queries::users::find_by_reference(pool, wanted).await {
            return Ok(id);
        }

        let members = crate::services::discord::list_guild_members(state.config())
            .await
            .ok_or("Discord ne répond pas : réessaie dans un instant")?;
        let lower = wanted.to_lowercase();
        let found = members.iter().find(|m| m.id == wanted)
            .or_else(|| members.iter().find(|m| m.username.to_lowercase() == lower))
            .or_else(|| {
                members.iter().find(|m| {
                    m.global_name.as_deref().is_some_and(|g| g.to_lowercase() == lower)
                })
            })
            .ok_or_else(|| format!("personne ne s'appelle « {wanted} » sur le serveur Discord"))?;

        crate::db::queries::users::ensure_for_guild_member(pool, found)
            .await
            .map_err(|e| e.to_string())
    }

    /// Format a date only.
    pub fn day(at: chrono::DateTime<chrono::Utc>) -> String {
        gamecloud_shared::clock::local(at).format("%d/%m/%Y").to_string()
    }

    /// Human-readable time remaining until `deadline`.
    pub fn time_left(deadline: chrono::DateTime<chrono::Utc>) -> String {
        let remaining = deadline - chrono::Utc::now();
        if remaining.num_seconds() <= 0 {
            return "terminée".to_string();
        }
        let days = remaining.num_days();
        if days >= 1 {
            return format!("{days} j restants");
        }
        let hours = remaining.num_hours();
        if hours >= 1 {
            return format!("{hours} h restantes");
        }
        format!("{} min restantes", remaining.num_minutes().max(1))
    }
}

// ---------------------------------------------------------------------------
// Me
// ---------------------------------------------------------------------------

/// The signed-in member, or `None` when nobody is signed in.
///
/// # Errors
/// Returns a `ServerFnError` only on an unexpected database failure; a
/// missing or invalid session is `Ok(None)`.
#[server(GetMe, "/_fn")]
pub async fn get_me() -> Result<Option<MeView>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::{
            roles::{Action, BureauRole, GlobalRank},
            xp::streak_multiplier,
        };

        let Some(state) = ctx::state() else {
            return Ok(None);
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(None);
        };

        let Some(record) = crate::db::queries::users::find_by_id(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?
        else {
            return Ok(None);
        };

        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let position = crate::db::queries::leaderboard::position_of(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        let admission = crate::db::queries::entrance::admission(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        let rank = GlobalRank::parse(&record.global_rank);
        // Progress is shown towards the next title, not a numbered level.
        let next = rank.next_milestone();
        let floor = rank.floor_xp();
        let (into, needed) = next.map_or((0, 0), |(_, at)| {
            ((record.xp_total - floor).clamp(0, at - floor), at - floor)
        });

        return Ok(Some(MeView {
            display_name: record.display_name(),
            avatar_url: record.avatar_custom_url.clone().or(record.avatar_url.clone()),
            xp_total: record.xp_total,
            next_rank_title: next.map(|(r, _)| r.title().to_string()),
            rank_xp_into: into,
            rank_xp_needed: needed,
            global_rank: record.global_rank.clone(),
            rank_title: rank.title().to_string(),
            rank_color: rank.ring_color().to_string(),
            bureau_title: record
                .bureau_role
                .as_deref()
                .and_then(BureauRole::parse)
                .map(|r| r.title().to_string()),
            bureau_role: record.bureau_role.clone(),
            office_titles: authority.offices.iter().map(|b| b.title().to_string()).collect(),
            streak_days: record.streak_days,
            streak_multiplier: streak_multiplier(record.streak_days),
            is_member: crate::db::queries::users::is_member(state.pool(), record.id)
                .await
                .unwrap_or(false),
            github_username: record.github_username.clone(),
            leaderboard_position: position,
            // A verified member who has not picked a track is still a
            // Visitor; that is the step the onboarding banner nags about.
            needs_onboarding: authority.tracks.is_empty(),
            can_access_admin: authority.can(Action::AccessAdminPanel),
            can_appoint: authority.can_appoint(),
            can_generate_qr: authority.can(Action::GenerateQrToken),
            can_review: authority
                .tracks
                .iter()
                .any(|m| m.role >= gamecloud_shared::roles::TrackRole::Reviewer),
            can_see_tests: authority.can(Action::AccessAdminPanel) || admission.candidate,
            is_candidate: admission.candidate,
        }));
    }

    #[cfg(not(feature = "ssr"))]
    Ok(None)
}

// ---------------------------------------------------------------------------
// Character sheet
// ---------------------------------------------------------------------------

/// Everything about the signed-in member.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetSheet, "/_fn")]
pub async fn get_sheet() -> Result<Option<SheetView>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::{SpecialBadge, Track};

        let Some(me) = get_me().await? else {
            return Ok(None);
        };
        let Some(state) = ctx::state() else {
            return Ok(None);
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(None);
        };

        let err = |e: crate::error::WebError| ServerFnError::new(e.to_string());

        let memberships = crate::db::queries::tracks::list_for_user(state.pool(), user_id)
            .await
            .map_err(err)?;
        let held = crate::db::queries::badges::list_for_user(state.pool(), user_id)
            .await
            .map_err(err)?;
        let history = crate::db::queries::users::xp_history(state.pool(), user_id, 20)
            .await
            .map_err(err)?;
        let attendance = crate::db::queries::qr::history_for_user(state.pool(), user_id)
            .await
            .map_err(err)?;

        let tracks = memberships
            .into_iter()
            .map(|m| {
                let track = Track::parse(&m.track);
                TrackView {
                    emoji: track.map_or("•", Track::emoji).to_string(),
                    color: track.map_or("#9aa0b3", Track::color_hex).to_string(),
                    id: m.track,
                    specialization: m.specialization,
                    role: m.track_role,
                    xp: m.track_xp,
                }
            })
            .collect();

        let held_ids: Vec<String> = held.iter().map(|b| b.badge_type.clone()).collect();
        let badges = SpecialBadge::ALL
            .iter()
            .map(|b| BadgeItem {
                id: b.as_str().to_string(),
                title: b.title().to_string(),
                description: b.description().to_string(),
                held: held_ids.iter().any(|h| h == b.as_str()),
            })
            .collect();

        let recent_xp = history
            .into_iter()
            .map(|row| XpEntry {
                amount: row.amount,
                source: row.source,
                track: row.track,
                description: row.description,
                when: ctx::stamp(row.created_at),
            })
            .collect();

        let attendance = attendance
            .into_iter()
            .map(|a| AttendanceEntry {
                event_name: a.display_name,
                xp: a.xp_rewarded,
                when: ctx::stamp(a.scanned_at),
            })
            .collect();

        return Ok(Some(SheetView {
            me,
            tracks,
            badges,
            recent_xp,
            attendance,
            projects: Vec::new(),
        }));
    }

    #[cfg(not(feature = "ssr"))]
    Ok(None)
}

// ---------------------------------------------------------------------------
// Leaderboard
// ---------------------------------------------------------------------------

/// The member title a leaderboard row shows.
///
/// The rank a leaderboard row shows: the one the platform holds.
///
/// There used to be a special case for accounts without a verified
/// email, whose stored rank was frozen at `Pending` and so had to be
/// recomputed from XP for display — from whatever XP the row carried,
/// which on the season board was the *season* total, so it understated
/// them. The stored rank now always follows lifetime XP (migration
/// 0025), so it is simply the answer.
#[cfg(feature = "ssr")]
fn shown_rank(row: &crate::db::queries::leaderboard::LeaderboardRow) -> gamecloud_shared::roles::GlobalRank {
    gamecloud_shared::roles::GlobalRank::parse(&row.global_rank)
}

/// A leaderboard for the given scope (`all`, `season` or `track`).
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetLeaderboard, "/_fn")]
pub async fn get_leaderboard(
    scope: String,
    track: Option<String>,
) -> Result<LeaderboardView, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(LeaderboardView::default());
        };
        let viewer = ctx::current_user_id(&state).await;
        let err = |e: crate::error::WebError| ServerFnError::new(e.to_string());

        // The board names members and their XP: it is for members. A
        // visitor, or an account that has not verified its address,
        // gets no rows — the page says why.
        if !ctx::is_registered(&state, viewer).await {
            return Ok(LeaderboardView {
                restricted: true,
                ..LeaderboardView::default()
            });
        }

        let (scope, label, rows) = match scope.as_str() {
            "all" => (
                "all".to_string(),
                None,
                crate::db::queries::leaderboard::all_time(state.pool(), 25)
                    .await
                    .map_err(err)?,
            ),
            "track" => {
                let track = track.unwrap_or_default();
                (
                    "track".to_string(),
                    Some(track.clone()),
                    crate::db::queries::leaderboard::by_track(state.pool(), &track, 25)
                        .await
                        .map_err(err)?,
                )
            }
            _ => {
                let season = crate::db::queries::seasons::current(state.pool())
                    .await
                    .map_err(err)?;
                match season {
                    Some(season) => (
                        "season".to_string(),
                        Some(season.name.clone()),
                        crate::db::queries::leaderboard::by_season(state.pool(), season.id, 25)
                            .await
                            .map_err(err)?,
                    ),
                    // Between seasons, show the permanent record rather
                    // than an empty table.
                    None => (
                        "all".to_string(),
                        None,
                        crate::db::queries::leaderboard::all_time(state.pool(), 25)
                            .await
                            .map_err(err)?,
                    ),
                }
            }
        };

        // On a track board the "rank" column holds the track role, so the
        // title and colour come from the track rather than the XP ladder.
        let track_color = (scope == "track")
            .then(|| label.as_deref().and_then(gamecloud_shared::roles::Track::parse))
            .flatten()
            .map(|t| t.color_hex().to_string());
        let entries = rows
            .into_iter()
            .enumerate()
            // Resolved before the row's fields are moved into the entry.
            .map(|(i, row)| (i, shown_rank(&row), row))
            .map(|(i, shown, row)| LeaderboardEntry {
                position: i + 1,
                is_me: viewer == Some(row.user_id),
                display_name: row.display_name,
                avatar_url: row.avatar_url,
                xp: row.xp,
                rank_title: match &track_color {
                    Some(_) => gamecloud_shared::roles::TrackRole::title_of(&row.global_rank)
                        .to_string(),
                    None => shown.title().to_string(),
                },
                rank_color: track_color
                    .clone()
                    .unwrap_or_else(|| shown.ring_color().to_string()),
                rank: row.global_rank,
                level: row.level,
                streak_days: row.streak_days,
            })
            .collect();

        return Ok(LeaderboardView {
            scope,
            label,
            entries,
            restricted: false,
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (scope, track);
        Ok(LeaderboardView::default())
    }
}

// ---------------------------------------------------------------------------
// Quests
// ---------------------------------------------------------------------------

/// Open quests with the viewer's progress.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetQuests, "/_fn")]
pub async fn get_quests() -> Result<Vec<QuestItem>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(Vec::new());
        };

        let rows = crate::db::queries::quests::active_for_user(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(rows
            .into_iter()
            .map(|q| QuestItem {
                id: q.id.to_string(),
                title: q.title,
                description: q.description,
                xp_reward: q.xp_reward,
                quest_type: q.quest_type,
                condition_label: condition_label(&q.condition_type, q.condition_value),
                progress: q.progress.min(q.condition_value),
                target: q.condition_value,
                track: q.track,
                completed: q.completed,
                time_left: ctx::time_left(q.ends_at),
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

/// Turn a condition into something a member can read.
#[cfg(feature = "ssr")]
fn condition_label(condition: &str, target: i32) -> String {
    match condition {
        "Push" => format!("Pousser du code {target} fois"),
        "Attend" => format!("Être présent à {target} événement(s)"),
        "Submit" => format!("Soumettre {target} projet(s)"),
        "Review" => format!("Rendre {target} revue(s)"),
        other => format!("{other} x{target}"),
    }
}

// ---------------------------------------------------------------------------
// Tracks
// ---------------------------------------------------------------------------

/// The 8 tracks with their specializations, flagged with what the
/// viewer already belongs to.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetTrackOptions, "/_fn")]
pub async fn get_track_options() -> Result<Vec<TrackOption>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::{specializations_for, Track};

        // The catalogue says who is in which track and what each one does:
        // association business, like the boards themselves.
        let joined: Vec<String> = match ctx::state() {
            Some(state) => match member_viewer(&state).await {
                Some(user_id) => crate::db::queries::tracks::list_for_user(state.pool(), user_id)
                    .await
                    .map_err(|e| ServerFnError::new(e.to_string()))?
                    .into_iter()
                    .map(|m| m.track)
                    .collect(),
                None => Vec::new(),
            },
            None => Vec::new(),
        };

        if let Some(state) = ctx::state() {
            if member_viewer(&state).await.is_none() {
                return Ok(Vec::new());
            }
        }

        return Ok(Track::ALL
            .iter()
            .map(|t| TrackOption {
                id: t.as_str().to_string(),
                emoji: t.emoji().to_string(),
                color: t.color_hex().to_string(),
                specializations: specializations_for(*t)
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect(),
                joined: joined.iter().any(|j| j == t.as_str()),
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

/// Join a track. This is the step that completes onboarding.
///
/// # Errors
/// Returns a `ServerFnError` carrying the domain message on failure.
#[server(JoinTrack, "/_fn")]
pub async fn join_track(
    track: String,
    specialization: Option<String>,
) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id =
            ctx::current_user_id(&state).await.ok_or_else(|| ServerFnError::new("not signed in"))?;

        let spec = specialization.filter(|s| !s.trim().is_empty());
        crate::db::queries::tracks::join(
            state.pool(),
            state.channels(),
            user_id,
            &track,
            spec.as_deref(),
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        // The track's project repositories open to them.
        crate::services::github::sync_member(&state, user_id, false);
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (track, specialization);
        Ok(())
    }
}

/// Leave a track. Its track XP is kept and comes back on rejoining.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not signed in, is not in
/// the track, or leads it.
#[server(LeaveTrack, "/_fn")]
pub async fn leave_track(track: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::tracks::{self, LeaveOutcome};
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id =
            ctx::current_user_id(&state).await.ok_or_else(|| ServerFnError::new("Connecte-toi d'abord."))?;
        return match tracks::leave(state.pool(), user_id, &track)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?
        {
            LeaveOutcome::Left => Ok(()),
            LeaveOutcome::NotMember => Err(ServerFnError::new("Tu ne fais pas partie de cette track.")),
            LeaveOutcome::LeadsTrack => Err(ServerFnError::new(
                "Tu diriges cette track : demande d'abord au Bureau de te remplacer.",
            )),
        };
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = track;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

/// Released projects, optionally filtered by track.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetProjects, "/_fn")]
pub async fn get_projects(track: Option<String>) -> Result<Vec<ProjectCard>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        let filter = track.filter(|t| !t.is_empty());
        // The Hall of Fame is the association's record, not a showcase:
        // only members see it.
        let Some(member) = member_viewer(&state).await else {
            return Ok(Vec::new());
        };
        let viewer = Some(member);
        let tracks = match viewer {
            Some(id) => {
                let authority = crate::db::queries::users::load_authority(state.pool(), id)
                    .await
                    .map_err(|e| ServerFnError::new(e.to_string()))?;
                crate::db::queries::users::visible_tracks(&authority)
            }
            None => Vec::new(),
        };

        let rows = crate::db::queries::projects::list(
            state.pool(),
            filter.as_deref(),
            &crate::db::queries::projects::Visibility {
                tracks: &tracks,
                viewer,
            },
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows.into_iter().map(to_card).collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = track;
        Ok(Vec::new())
    }
}

/// One project with its contributors and verdicts.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetProject, "/_fn")]
pub async fn get_project(id: String) -> Result<Option<ProjectDetailView>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(None);
        };
        let Ok(uuid) = id.parse::<uuid::Uuid>() else {
            return Ok(None);
        };

        let detail = match crate::db::queries::projects::detail(state.pool(), uuid).await {
            Ok(d) => d,
            Err(crate::error::WebError::NotFound) => return Ok(None),
            Err(e) => return Err(ServerFnError::new(e.to_string())),
        };
        // Unpublished work is for the people concerned; to anyone else
        // the project does not exist.
        if member_viewer(&state).await.is_none() || !viewer_may_see(&state, &detail).await {
            return Ok(None);
        }

        let rights = project_rights(&state, &detail).await;

        return Ok(Some(ProjectDetailView {
            card: to_card(detail.summary.clone()),
            long_description: detail.long_description,
            github_repo_url: detail.github_repo_url,
            itch_url: detail.itch_url,
            screenshots: detail.screenshots,
            contributors: detail
                .contributors
                .into_iter()
                .map(|c| ContributorItem {
                    display_name: c.display_name,
                    avatar_url: c.avatar_url,
                    track: c.track,
                    role: c.role_in_project,
                })
                .collect(),
            validations: detail
                .validations
                .iter()
                .map(|v| VerdictItem {
                    track: v.track.clone(),
                    status: v.status.clone(),
                    reviewer_name: v.reviewer_name.clone(),
                    feedback: v.feedback.clone(),
                })
                .collect(),
            rights,
        }));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(None)
    }
}

/// The viewer, only when they belong to the association: signed in and
/// with their Epitech address verified. Internal pages — projects,
/// resources, shares, track boards — answer nothing to anybody else, so
/// that a stranger who guesses a URL learns nothing.
#[cfg(feature = "ssr")]
async fn member_viewer(state: &crate::state::AppState) -> Option<uuid::Uuid> {
    let id = ctx::current_user_id(state).await?;
    // `is_member` already reads the row, and an unknown id is not a member.
    crate::db::queries::users::is_member(state.pool(), id)
        .await
        .unwrap_or(false)
        .then_some(id)
}

/// Whether the current viewer may see this project at all.
#[cfg(feature = "ssr")]
async fn viewer_may_see(
    state: &crate::state::AppState,
    detail: &crate::db::queries::projects::ProjectDetail,
) -> bool {
    let viewer = match ctx::current_user_id(state).await {
        Some(id) => crate::db::queries::users::load_authority(state.pool(), id)
            .await
            .ok()
            .map(|authority| (id, authority)),
        None => None,
    };
    crate::db::queries::projects::may_view(detail, viewer.as_ref().map(|(id, a)| (*id, a)))
}

/// What the signed-in member may do on this project.
///
/// Computed here rather than in the browser: the UI decides what to
/// draw, never what is permitted. Every button these flags reveal calls
/// an endpoint that checks the same right again.
#[cfg(feature = "ssr")]
async fn project_rights(
    state: &crate::state::AppState,
    detail: &crate::db::queries::projects::ProjectDetail,
) -> ProjectRights {
    use gamecloud_shared::{projects::ProjectStatus, roles::Action, roles::Track};

    let Some(user_id) = ctx::current_user_id(state).await else {
        return ProjectRights::default();
    };
    let Ok(authority) = crate::db::queries::users::load_authority(state.pool(), user_id).await
    else {
        return ProjectRights::default();
    };

    let status = ProjectStatus::parse(&detail.summary.status);
    let primary = Track::parse(&detail.summary.primary_track);

    // A verdict is only invited for a track that is actually waiting on
    // one, from somebody holding the rank in that track, and never on
    // your own project.
    let is_author = detail.contributors.iter().any(|c| c.user_id == user_id);
    let reviewable_tracks = detail
        .validations
        .iter()
        .filter(|v| v.status == "Pending")
        .filter_map(|v| Track::parse(&v.track))
        .filter(|t| authority.can(Action::ReviewProjectForTrack(*t)))
        .filter(|_| !is_author && status == Some(ProjectStatus::InReview))
        .map(|t| t.as_str().to_string())
        .collect();

    let on_team = detail.contributors.iter().any(|c| c.user_id == user_id);
    let leads_it = primary.is_some_and(|t| {
        authority.has_track_role(t, gamecloud_shared::roles::TrackRole::CoLead)
    });

    ProjectRights {
        can_upload: on_team || leads_it,
        can_submit: status.is_some_and(|s| {
            s.allowed_next().contains(&ProjectStatus::InReview)
        }) && authority.can(Action::SubmitProjectForReview)
            && crate::db::queries::projects::may_manage(detail, user_id, &authority),
        can_release: status == Some(ProjectStatus::Approved)
            && primary.is_some_and(|t| authority.can(Action::PublishProjectAsReleased(t))),
        reviewable_tracks,
    }
}

#[cfg(feature = "ssr")]
fn to_card(summary: crate::db::queries::projects::ProjectSummary) -> ProjectCard {
    use gamecloud_shared::{projects::Rarity, roles::Track};

    let rarity_color = match summary.rarity.as_str() {
        "Rare" => Rarity::Rare.color_hex(),
        "Epic" => Rarity::Epic.color_hex(),
        "Legendary" => Rarity::Legendary.color_hex(),
        "Mythic" => Rarity::Mythic.color_hex(),
        _ => Rarity::Common.color_hex(),
    };

    ProjectCard {
        id: summary.id.to_string(),
        name: summary.name,
        short_description: summary.short_description,
        track_emoji: Track::parse(&summary.primary_track)
            .map_or("•", Track::emoji)
            .to_string(),
        track: summary.primary_track,
        status: summary.status,
        rarity: summary.rarity,
        rarity_color: rarity_color.to_string(),
        thumbnail_url: summary.thumbnail_url,
        contributor_count: summary.contributor_count,
        released_on: summary.released_at.map(ctx::day),
    }
}

// ---------------------------------------------------------------------------
// QR scanning
// ---------------------------------------------------------------------------

/// Claim a QR token on behalf of the signed-in member.
///
/// # Errors
/// Returns a `ServerFnError` carrying the domain message — "you have
/// already scanned this code", "this code has reached its scan limit"
/// and so on — so the page can show it verbatim.
#[server(ScanQr, "/_fn")]
pub async fn scan_qr(token: String) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id =
            ctx::current_user_id(&state).await.ok_or_else(|| ServerFnError::new("not signed in"))?;

        crate::services::jwt::verify_qr(&state.config().jwt_secret, &token)
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        let claimed = crate::db::queries::qr::claim_qr_token(
            state.pool(),
            state.channels(),
            &token,
            user_id,
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(format!(
            "Présence enregistrée : {} (+{} XP)",
            claimed.event_name, claimed.xp_awarded
        ));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = token;
        Ok(String::new())
    }
}

// ---------------------------------------------------------------------------
// The review circuit
// ---------------------------------------------------------------------------

/// Projects waiting for the caller's verdict.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetReviewQueue, "/_fn")]
pub async fn get_review_queue() -> Result<Vec<ReviewItem>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(Vec::new());
        };
        let rows = crate::db::queries::projects::review_queue(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows
            .into_iter()
            .map(|r| ReviewItem {
                project_id: r.project_id.to_string(),
                name: r.name,
                short_description: r.short_description,
                track: r.track,
                author_name: r.author_name,
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

/// Render a verdict on one track of a project.
///
/// # Errors
/// Returns a `ServerFnError` carrying the domain message — a rejection
/// with no feedback, a track the caller cannot judge, a project no
/// longer in review.
#[server(ReviewProject, "/_fn")]
pub async fn review_project(
    project_id: String,
    track: String,
    verdict: String,
    feedback: Option<String>,
    score: Option<i32>,
) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::{projects::Verdict, roles::Action, roles::Track};

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;

        let id = project_id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("unknown project"))?;
        let parsed_track =
            Track::parse(&track).ok_or_else(|| ServerFnError::new("unknown track"))?;
        let parsed_verdict = Verdict::parse(&verdict)
            .ok_or_else(|| ServerFnError::new("unknown verdict"))?;

        // The same check the REST route makes. The UI hides what you
        // cannot do; this is what stops you doing it anyway.
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::ReviewProjectForTrack(parsed_track)) {
            return Err(ServerFnError::new(
                "vous n'avez pas le rang de relecteur sur cette track",
            ));
        }

        let status = crate::db::queries::projects::record_verdict(
            state.pool(),
            state.channels(),
            user_id,
            &crate::db::queries::projects::Judgement {
                project_id: id,
                track: parsed_track.as_str(),
                verdict: parsed_verdict,
                feedback: feedback.as_deref().filter(|f| !f.trim().is_empty()),
                score,
            },
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(status.as_str().to_string());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (project_id, track, verdict, feedback, score);
        Ok(String::new())
    }
}

/// Open a review round on a project.
///
/// # Errors
/// Returns a `ServerFnError` on a refused transition or a missing right.
#[server(SubmitProject, "/_fn")]
pub async fn submit_project(project_id: String) -> Result<Vec<String>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let id = project_id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("unknown project"))?;

        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::SubmitProjectForReview) {
            return Err(ServerFnError::new("rang insuffisant pour soumettre"));
        }
        let detail = crate::db::queries::projects::detail(state.pool(), id)
            .await
            .map_err(|_| ServerFnError::new("projet introuvable"))?;
        if !crate::db::queries::projects::may_manage(&detail, user_id, &authority) {
            return Err(ServerFnError::new("seule l'équipe du projet peut le soumettre"));
        }

        return crate::db::queries::projects::submit_for_review(
            state.pool(),
            state.channels(),
            user_id,
            id,
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = project_id;
        Ok(Vec::new())
    }
}

// ---------------------------------------------------------------------------
// Authoring and Bureau actions
// ---------------------------------------------------------------------------

/// Create a project, and its GitHub repository when configured.
///
/// # Errors
/// Returns a `ServerFnError` on a validation failure or a missing right.
#[server(CreateProject, "/_fn")]
pub async fn create_project(
    name: String,
    short_description: String,
    primary_track: String,
    other_tracks: String,
    open_to_all: bool,
    epitech_level: String,
) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;

        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::CreateProject) {
            return Err(ServerFnError::new(
                "Seuls les responsables et co-responsables de track, le Président, le Vice-Président et le Secrétaire créent des projets.",
            ));
        }

        let new = crate::db::queries::projects::NewProject {
            name,
            short_description: (!short_description.trim().is_empty())
                .then_some(short_description),
            long_description: None,
            primary_track,
            other_tracks: other_tracks
                .split(',')
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect(),
            open_to_all,
            epitech_level: (!epitech_level.trim().is_empty()).then_some(epitech_level),
            block_number: None,
            github_repo_url: None,
            itch_url: None,
        };

        if !crate::db::queries::projects::may_create(&new, &authority) {
            return Err(ServerFnError::new(if new.open_to_all {
                "Seuls le Président, le Vice-Président et le Secrétaire ouvrent un projet à tout le monde."
            } else {
                "Tu ne peux créer un projet que pour les tracks dont tu es responsable ou co-responsable."
            }));
        }

        let id = crate::db::queries::projects::create(state.pool(), user_id, &new)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        // The repository is a convenience, not a precondition: GitHub
        // being down must not stop a member starting a project, so a
        // failure is logged and the project stands without one.
        let author_login = crate::db::queries::users::find_by_id(state.pool(), user_id)
            .await
            .ok()
            .flatten()
            .and_then(|u| u.github_username);
        crate::services::github::provision_project_repo(
            &state,
            &crate::services::github::NewRepo {
                project_id: id,
                name: &new.name,
                description: new.short_description.as_deref(),
                author_login: author_login.as_deref(),
            },
        )
        .await;

        return Ok(id.to_string());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (name, short_description, primary_track, other_tracks, open_to_all, epitech_level);
        Ok(String::new())
    }
}

/// The tracks the caller may create a project for, and whether they may
/// open one to everybody.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetProjectCreationRights, "/_fn")]
pub async fn get_project_creation_rights() -> Result<crate::api::ProjectCreationRights, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::{Action, Track};

        let Some(state) = ctx::state() else {
            return Ok(crate::api::ProjectCreationRights::default());
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(crate::api::ProjectCreationRights::default());
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let has_github = crate::db::queries::users::find_by_id(state.pool(), user_id)
            .await
            .ok()
            .flatten()
            .and_then(|u| u.github_username)
            .is_some();
        return Ok(crate::api::ProjectCreationRights {
            tracks: Track::ALL
                .iter()
                .filter(|t| authority.can(Action::CreateProjectFor(**t)))
                .map(|t| t.as_str().to_string())
                .collect(),
            open_to_all: authority.can(Action::CreateOpenProject),
            has_github,
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        Ok(crate::api::ProjectCreationRights::default())
    }
}

/// Link the caller's GitHub account. It credits their commits, invites
/// them into the association's GitHub organisation and gives them push
/// access to the repositories of their projects.
///
/// # Errors
/// Returns a `ServerFnError` for an invalid login, or one already linked
/// to another member.
#[server(SetGithubAccount, "/_fn")]
pub async fn set_github_account(login: String) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("Connecte-toi d'abord."))?;
        // A pasted profile link works as well as the bare login.
        let login = login
            .trim()
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .trim_start_matches('@')
            .to_string();
        let previous = crate::db::queries::users::find_by_id(state.pool(), user_id)
            .await
            .ok()
            .flatten()
            .and_then(|u| u.github_username);
        let update = crate::db::queries::users::ProfileUpdate {
            github_username: Some(login.clone()),
            ..Default::default()
        };
        crate::db::queries::users::update_profile(state.pool(), user_id, &update)
            .await
            .map_err(|e| {
                ServerFnError::new(match e {
                    crate::error::WebError::Validation(_) => {
                        "Ce nom d'utilisateur GitHub n'est pas valide.".to_string()
                    }
                    crate::error::WebError::Conflict(_) => {
                        "Ce compte GitHub est déjà lié à un autre membre.".to_string()
                    }
                    other => other.to_string(),
                })
            })?;
        crate::services::github::sync_member(&state, user_id, true);
        if previous.as_deref() != Some(login.as_str()) {
            crate::services::github::announce_link(&state, user_id, &login).await;
        }
        return Ok(format!(
            "Compte GitHub {login} lié. Une invitation à rejoindre l'organisation de l'association t'est envoyée : accepte-la depuis l'e-mail de GitHub ou sur github.com."
        ));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = login;
        Ok(String::new())
    }
}

/// Every member and where they stand with GitHub: no account linked,
/// invitation pending, or in the organisation. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller lacks the Bureau panel.
#[server(GetGithubRoster, "/_fn")]
pub async fn get_github_roster() -> Result<Vec<crate::api::GithubRosterEntry>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::AccessAdminPanel) {
            return Err(ServerFnError::new("réservé au Bureau"));
        }

        let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT member_display_name(current_title, discord_global_name, discord_username, discord_id), \
                    COALESCE(discord_username, ''), github_username \
               FROM users WHERE NOT candidate ORDER BY lower(COALESCE(discord_username, ''))",
        )
        .fetch_all(state.pool())
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        let people = match state.github() {
            Some(github) => github.org_people().await.map_err(|e| tracing::warn!(error = %e, "github: organisation not listed")).ok(),
            None => None,
        };
        let mut out: Vec<crate::api::GithubRosterEntry> = rows
            .into_iter()
            .map(|(name, username, github)| {
                let status = match (&github, &people) {
                    (None, _) => "missing",
                    (Some(_), None) => "unknown",
                    (Some(l), Some((members, invited))) => {
                        let l = l.to_lowercase();
                        if members.contains(&l) {
                            "member"
                        } else if invited.contains(&l) {
                            "invited"
                        } else {
                            "unknown"
                        }
                    }
                };
                crate::api::GithubRosterEntry { name, username, github, status: status.to_string() }
            })
            .collect();
        // Those to chase first.
        let order = |s: &str| match s {
            "missing" => 0,
            "invited" => 1,
            "unknown" => 2,
            _ => 3,
        };
        out.sort_by_key(|e| order(&e.status));
        return Ok(out);
    }

    #[cfg(not(feature = "ssr"))]
    {
        Ok(Vec::new())
    }
}

/// Send again every member's GitHub invitation and repository access —
/// after the token was replaced, or for those who let theirs expire.
/// Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller lacks the Bureau panel.
#[server(ResyncGithub, "/_fn")]
pub async fn resync_github() -> Result<u32, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::AccessAdminPanel) {
            return Err(ServerFnError::new("réservé au Bureau"));
        }
        let Some(github) = state.github() else {
            return Err(ServerFnError::new("GitHub n'est pas configuré sur la plateforme."));
        };
        // Already in the organisation: nothing to send again.
        let (members, _) = github
            .org_people()
            .await
            .map_err(|_| ServerFnError::new("GitHub refuse le jeton de la plateforme : il faut le remplacer."))?;
        let rows: Vec<(uuid::Uuid, String)> = sqlx::query_as(
            "SELECT id, github_username FROM users WHERE github_username IS NOT NULL AND NOT candidate",
        )
        .fetch_all(state.pool())
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        let mut sent = 0;
        for (id, login) in rows {
            let in_org = members.contains(&login.to_lowercase());
            crate::services::github::sync_member(&state, id, !in_org);
            if !in_org {
                sent += 1;
            }
        }
        return Ok(sent);
    }

    #[cfg(not(feature = "ssr"))]
    {
        Ok(0)
    }
}

/// Grant or revoke XP by hand. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller lacks `GrantManualXp`.
#[server(GrantXp, "/_fn")]
pub async fn grant_xp(
    member: String,
    amount: i32,
    reason: String,
) -> Result<i32, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::{roles::Action, xp::XpSource};

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;

        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::GrantManualXp) {
            return Err(ServerFnError::new("réservé au Bureau exécutif"));
        }
        if reason.trim().is_empty() {
            return Err(ServerFnError::new("une attribution manuelle doit être motivée"));
        }

        // Accept a platform id or a Discord id, because the Bureau reads
        // names in Discord and ids on the platform.
        let target = ctx::resolve_member(&state, &member)
            .await
            .map_err(ServerFnError::new)?;

        let outcome = crate::db::queries::xp::grant(
            state.pool(),
            state.channels(),
            &crate::db::queries::xp::XpGrant::new(target, amount, XpSource::Manual)
                .describe(reason.trim())
                .exact(),
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        crate::db::queries::audit::record(
            state.pool(),
            Some(user_id),
            "admin.grant_xp",
            Some("user"),
            Some(target),
            serde_json::json!({ "amount": amount, "reason": reason }),
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(outcome.awarded);
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (member, amount, reason);
        Ok(0)
    }
}

/// Whether a value is an identifier rather than something to read: a UUID
/// or a Discord snowflake.
#[cfg(feature = "ssr")]
fn looks_like_id(text: &str) -> bool {
    uuid::Uuid::parse_str(text).is_ok() || (text.len() >= 15 && text.chars().all(|c| c.is_ascii_digit()))
}

/// What a journal entry records, in words.
#[cfg(feature = "ssr")]
fn audit_label(action: &str) -> String {
    match action {
        "admin.add_office" => "Office attribué",
        "admin.remove_office" => "Office retiré",
        "admin.set_bureau_role" => "Office du Bureau modifié",
        "admin.set_track_role" => "Titre de track nommé",
        "admin.grant_xp" => "XP attribuée à la main",
        "admin.award_badge" => "Badge décerné",
        "admin.create_season" => "Saison ouverte",
        "draftbot.level_up" => "Niveau DraftBot reporté",
        "entrance.access_granted" => "Test d'entrée : sujet autorisé",
        "entrance.access_refused" => "Test d'entrée : préinscription refusée",
        "entrance.admitted" => "Test d'entrée : candidat admis",
        "entrance.rejected" => "Test d'entrée : candidat non retenu",
        "entrance.link_reissued" => "Test d'entrée : lien de suivi renvoyé",
        "project.created" => "Projet créé",
        "project.submitted" => "Projet soumis à la relecture",
        "project.reviewed" => "Projet relu",
        "project.released" => "Projet publié",
        "quest.created" => "Quête ouverte",
        "resource.validated" => "Ressource validée",
        "jam.created" => "Game jam ouverte",
        "jam.deleted" => "Game jam supprimée",
        "jam.results_published" => "Résultats de game jam publiés",
        "involvement.reviewed" => "Implication : décision du président ou du vice-président",
        "involvement.max_granted" => "Implication maximale garantie",
        "involvement.max_lifted" => "Implication maximale retirée",
        other => return other.to_string(),
    }
    .to_string()
}

/// A journal detail's key, in words.
#[cfg(feature = "ssr")]
fn audit_key(key: &str) -> String {
    match key {
        "amount" => "montant",
        "awarded" => "crédité",
        "reason" => "motif",
        "role" => "titre",
        "name" => "nom",
        "title" => "intitulé",
        "status" => "statut",
        "target" => "objectif",
        "xp_reward" => "récompense (XP)",
        other => return other.replace('_', " "),
    }
    .to_string()
}

/// A journal detail's stored value, in words where it is a code.
#[cfg(feature = "ssr")]
fn audit_value(value: &str) -> String {
    let words = match value {
        "Lead" => "Responsable",
        "CoLead" => "Co-responsable",
        "Observer" => "Observateur",
        "Approved" => "Approuvé",
        "Rejected" => "Refusé",
        "Admitted" => "Admis",
        "Review" => "Revues",
        "Push" => "Pushs",
        _ => {
            if let Some(office) = gamecloud_shared::roles::BureauRole::parse(value) {
                return office.plain().to_string();
            }
            return value.to_string();
        }
    };
    words.to_string()
}

/// An audit line's detail, readable and without identifiers: the member it
/// concerns by pseudo, then the recorded facts, skipping every id.
#[cfg(feature = "ssr")]
fn audit_detail(target: Option<&str>, metadata: Option<&serde_json::Value>) -> String {
    use serde_json::Value;

    fn scalar(value: &Value) -> Option<String> {
        match value {
            Value::String(text) => Some(text.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(if *b { "oui" } else { "non" }.to_string()),
            _ => None,
        }
    }

    let mut parts: Vec<String> = target.map(|t| format!("membre : {t}")).into_iter().collect();
    if let Some(Value::Object(map)) = metadata {
        for (key, value) in map {
            if key == "id" || key.ends_with("_id") || key.ends_with("_ids") {
                continue;
            }
            let text = match value {
                Value::Array(items) => items
                    .iter()
                    .filter_map(scalar)
                    .filter(|t| !looks_like_id(t))
                    .collect::<Vec<_>>()
                    .join(", "),
                other => scalar(other).filter(|t| !looks_like_id(t)).unwrap_or_default(),
            };
            if !text.is_empty() {
                parts.push(format!("{} : {}", audit_key(key), audit_value(&text)));
            }
        }
    }
    parts.join(" · ")
}

#[cfg(all(test, feature = "ssr"))]
mod audit_detail_tests {
    use super::{audit_detail, audit_label};

    #[test]
    fn journal_actions_read_as_words() {
        assert_eq!(audit_label("admin.grant_xp"), "XP attribuée à la main");
        assert_eq!(audit_label("entrance.admitted"), "Test d'entrée : candidat admis");
        // An action nobody named yet still shows, as recorded.
        assert_eq!(audit_label("future.thing"), "future.thing");
    }

    #[test]
    fn stored_codes_read_as_words() {
        let metadata = serde_json::json!({ "role": "Lead", "track": "Audio" });
        let detail = audit_detail(Some("crimad"), Some(&metadata));
        assert!(detail.contains("titre : Responsable"));
        assert!(detail.contains("track : Audio"));
    }

    #[test]
    fn identifiers_never_reach_the_journal() {
        let metadata = serde_json::json!({
            "user_id": "20c67afb-f5cb-48c4-99d1-d1a0996694b4",
            "discord": "865973472223428608",
            "amount": 50,
            "reason": "Aide au stand",
            "tracks": ["Audio", "20c67afb-f5cb-48c4-99d1-d1a0996694b4"],
        });
        let detail = audit_detail(Some("fred04"), Some(&metadata));
        assert!(detail.contains("membre : fred04"));
        assert!(detail.contains("montant : 50"));
        assert!(detail.contains("motif : Aide au stand"));
        assert!(detail.contains("tracks : Audio"));
        assert!(!detail.contains("20c67afb"));
        assert!(!detail.contains("865973472223428608"));
    }
}

/// Recent audit entries, for the Bureau panel.
///
/// # Errors
/// Returns a `ServerFnError` when the caller lacks `ViewAuditLogs`.
#[server(GetAudit, "/_fn")]
pub async fn get_audit() -> Result<Vec<AuditLine>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(Vec::new());
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::ViewAuditLogs) {
            return Err(ServerFnError::new("réservé au Bureau exécutif"));
        }

        let rows = crate::db::queries::audit::recent(state.pool(), 50)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows
            .into_iter()
            .map(|a| AuditLine {
                actor: a.actor_name.clone().unwrap_or_else(|| "la plateforme".into()),
                detail: audit_detail(a.target_name.as_deref(), a.metadata.as_ref()),
                action: audit_label(&a.action),
                when: ctx::stamp(a.created_at),
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

// ---------------------------------------------------------------------------
// Resource library
// ---------------------------------------------------------------------------

/// The resource library, as the viewer may see it.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetResources, "/_fn")]
pub async fn get_resources() -> Result<Vec<ResourceItem>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        // The library is what the association recommends to its own.
        let Some(user_id) = member_viewer(&state).await else {
            return Ok(Vec::new());
        };

        // Unvalidated submissions are shown only to members who can
        // validate them, so what everyone else browses is a library the
        // club has vouched for.
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let may_validate = authority.can(Action::ValidateResource);

        let rows = crate::db::queries::resources::list(state.pool(), user_id, None, may_validate)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(rows
            .into_iter()
            .map(|r| ResourceItem {
                id: r.id.to_string(),
                title: r.title,
                url: r.url,
                kind: r.resource_type,
                tracks: r.tracks,
                level: r.level,
                submitted_by: r.submitted_by_name,
                validated: r.is_validated,
                votes: r.votes,
                has_voted: r.has_voted,
                may_validate,
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

/// Submit a resource to the library.
///
/// # Errors
/// Returns a `ServerFnError` on a validation failure.
#[server(SubmitResource, "/_fn")]
pub async fn submit_resource(
    title: String,
    url: String,
    kind: String,
    track: String,
) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("connecte-toi pour proposer une ressource"))?;
        // Same rule as the REST route: proposing is for members.
        if !ctx::is_registered(&state, Some(user_id)).await {
            return Err(ServerFnError::new(
                "proposer une ressource est réservé aux membres de l'association",
            ));
        }

        let new = crate::db::queries::resources::NewResource {
            title,
            url,
            resource_type: (!kind.trim().is_empty()).then_some(kind),
            tracks: if track.trim().is_empty() {
                Vec::new()
            } else {
                vec![track]
            },
            specializations: Vec::new(),
            level: None,
        };

        crate::db::queries::resources::submit(state.pool(), state.channels(), user_id, &new)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (title, url, kind, track);
        Ok(())
    }
}

/// Vote for a resource, or validate it when entitled.
///
/// # Errors
/// Returns a `ServerFnError` carrying the domain message.
#[server(ActOnResource, "/_fn")]
pub async fn act_on_resource(id: String, action: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let resource_id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("unknown resource"))?;

        match action.as_str() {
            "vote" => crate::db::queries::resources::vote(state.pool(), user_id, resource_id)
                .await
                .map(|_| ())
                .map_err(|e| ServerFnError::new(e.to_string())),
            "unvote" => crate::db::queries::resources::unvote(state.pool(), user_id, resource_id)
                .await
                .map(|_| ())
                .map_err(|e| ServerFnError::new(e.to_string())),
            "validate" => {
                let authority =
                    crate::db::queries::users::load_authority(state.pool(), user_id)
                        .await
                        .map_err(|e| ServerFnError::new(e.to_string()))?;
                if !authority.can(Action::ValidateResource) {
                    return Err(ServerFnError::new(
                        "réservé à l'Archiviste et aux responsables de track",
                    ));
                }
                crate::db::queries::resources::validate_entry(
                    state.pool(),
                    state.channels(),
                    user_id,
                    resource_id,
                )
                .await
                .map(|_| ())
                .map_err(|e| ServerFnError::new(e.to_string()))
            }
            other => Err(ServerFnError::new(format!("unknown action {other}"))),
        }
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (id, action);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Member shares
// ---------------------------------------------------------------------------

/// Every share, and what the viewer may do with them.
///
/// The list is visible to anyone, signed in or not: it is the club's
/// shelf. Downloading and posting are for members, and are enforced by
/// the routes in `routes::shares`, not by what this reports.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetShares, "/_fn")]
pub async fn get_shares() -> Result<SharesView, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let Some(state) = ctx::state() else {
            return Ok(SharesView::default());
        };
        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());

        // Members only: what members put on the shelf stays between them.
        if member_viewer(&state).await.is_none() {
            return Ok(SharesView::default());
        }
        let viewer = ctx::current_user_id(&state).await;
        let (can_upload, moderator) = match viewer {
            Some(id) => {
                let verified = crate::db::queries::users::is_member(state.pool(), id)
                    .await
                    .map_err(fail)?;
                let authority = crate::db::queries::users::load_authority(state.pool(), id)
                    .await
                    .map_err(fail)?;
                (verified, authority.can(Action::ModerateContent))
            }
            None => (false, false),
        };

        let rows = crate::db::queries::shares::list(state.pool())
            .await
            .map_err(fail)?;

        return Ok(SharesView {
            signed_in: viewer.is_some(),
            can_upload,
            items: rows
                .into_iter()
                .map(|s| ShareItem {
                    id: s.id.to_string(),
                    kind_label: crate::db::queries::shares::kind_label(&s.kind).to_string(),
                    host: s
                        .url
                        .as_deref()
                        .and_then(|u| url::Url::parse(u).ok())
                        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())),
                    is_link: s.url.is_some(),
                    size: s.size_bytes.map(crate::api::format_bytes),
                    filename: s.filename,
                    title: s.title,
                    description: s.description,
                    kind: s.kind,
                    downloads: s.download_count,
                    author: s.uploaded_by_name,
                    when: ctx::day(s.created_at),
                    may_delete: moderator || viewer == Some(s.uploaded_by),
                })
                .collect(),
        });
    }

    #[cfg(not(feature = "ssr"))]
    Ok(SharesView::default())
}

/// Remove a share. Its author, or moderation.
///
/// # Errors
/// Returns a `ServerFnError` when the caller may not remove it.
#[server(DeleteShare, "/_fn")]
pub async fn delete_share(id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("connecte-toi d'abord"))?;
        let share_id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("partage introuvable"))?;

        let share = crate::db::queries::shares::find(state.pool(), share_id)
            .await
            .map_err(fail)?;
        if share.uploaded_by != user_id {
            let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
                .await
                .map_err(fail)?;
            if !authority.can(Action::ModerateContent) {
                return Err(ServerFnError::new(
                    "seul l'auteur ou la modération peut retirer ce partage",
                ));
            }
        }

        let stored = crate::db::queries::shares::delete(state.pool(), share_id)
            .await
            .map_err(fail)?;
        if let Some(name) = stored {
            let _ = tokio::fs::remove_file(state.config().shares_dir.join(name)).await;
        }
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Chat with Kumo
// ---------------------------------------------------------------------------

/// Cookie that finds a visitor's conversation with Kumo again.
#[cfg(feature = "ssr")]
const KUMO_CHAT_COOKIE: &str = "gc_kumo_chat";

/// The conversation this browser, or this signed-in member, already has.
#[cfg(feature = "ssr")]
async fn current_conversation(
    state: &crate::state::AppState,
) -> Result<Option<uuid::Uuid>, ServerFnError> {
    use crate::db::queries::kumo_chat;

    let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
    if let Some(token) = ctx::cookie(KUMO_CHAT_COOKIE) {
        let hash = crate::services::tokens::hash(&token);
        if let Some(id) = kumo_chat::find_by_token(state.pool(), &hash).await.map_err(fail)? {
            return Ok(Some(id));
        }
    }
    match ctx::current_user_id(state).await {
        Some(user) => kumo_chat::latest_for_user(state.pool(), user).await.map_err(fail),
        None => Ok(None),
    }
}

/// Give this browser the cookie of a new conversation.
#[cfg(feature = "ssr")]
fn remember_conversation(state: &crate::state::AppState, token: &str) {
    use axum_extra::extract::cookie::{Cookie, SameSite};

    let Some(response) = use_context::<leptos_axum::ResponseOptions>() else {
        return;
    };
    let cookie = Cookie::build((KUMO_CHAT_COOKIE, token.to_string()))
        .http_only(true)
        .secure(state.config().is_production)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(time::Duration::days(30))
        .build();
    if let Ok(value) = axum::http::HeaderValue::from_str(&cookie.to_string()) {
        response.append_header(axum::http::header::SET_COOKIE, value);
    }
}

/// The viewer's conversation with Kumo, if they have one.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetKumoChat, "/_fn")]
pub async fn get_kumo_chat() -> Result<KumoChatView, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(KumoChatView::default());
        };
        let Some(conversation) = current_conversation(&state).await? else {
            return Ok(KumoChatView::default());
        };
        let rows = crate::db::queries::kumo_chat::messages(state.pool(), conversation)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        // Answers written on Discord can mention members: they read as pseudos.
        let mentioned: Vec<String> = rows
            .iter()
            .flat_map(|m| gamecloud_shared::mentions::mentioned_users(&m.body))
            .map(|id| id.to_string())
            .collect();
        let pseudos = crate::db::queries::users::pseudos_by_discord_id(state.pool(), &mentioned)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(KumoChatView {
            messages: rows
                .into_iter()
                .map(|m| ChatMessage {
                    status: if m.from_kumo {
                        "kumo"
                    } else if m.relay_failed {
                        "failed"
                    } else if m.relayed_at.is_some() {
                        "relayed"
                    } else {
                        "pending"
                    }
                    .to_string(),
                    author: if m.from_kumo {
                        m.answered_by
                            .clone()
                            .map_or_else(|| "Kumo".to_string(), |name| format!("{name} (Bureau)"))
                    } else {
                        String::new()
                    },
                    from_kumo: m.from_kumo,
                    body: gamecloud_shared::mentions::humanize(&m.body, |id| pseudos.get(&id.to_string()).cloned()),
                    when: format!("{} UTC", ctx::stamp(m.created_at)),
                })
                .collect(),
        });
    }

    #[cfg(not(feature = "ssr"))]
    Ok(KumoChatView::default())
}

/// Write to Kumo. Needs no account.
///
/// The first message starts the conversation and gives the browser its
/// cookie. The bot relays the message to Kumo within a few seconds.
///
/// # Errors
/// Returns a `ServerFnError` for an empty or overlong message, or when
/// the conversation, or Kumo's channel as a whole, is sending too much.
#[server(SendKumoMessage, "/_fn")]
pub async fn send_kumo_message(body: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::kumo_chat;

        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let body = kumo_chat::validate_body(&body).map_err(ServerFnError::new)?;

        if kumo_chat::pending_total(state.pool()).await.map_err(fail)? >= kumo_chat::MAX_PENDING_TOTAL {
            return Err(ServerFnError::new(
                "Kumo reçoit beaucoup de messages en ce moment, réessaie dans quelques minutes",
            ));
        }

        let viewer = ctx::current_user_id(&state).await;
        let conversation = if let Some(id) = current_conversation(&state).await? {
            id
        } else {
            let token = crate::services::tokens::generate();
            let id = kumo_chat::create(state.pool(), &crate::services::tokens::hash(&token), viewer)
                .await
                .map_err(fail)?;
            remember_conversation(&state, &token);
            id
        };
        if let Some(user) = viewer {
            kumo_chat::attach_user(state.pool(), conversation, user).await.map_err(fail)?;
        }

        if kumo_chat::recent_from_visitor(state.pool(), conversation).await.map_err(fail)?
            >= kumo_chat::MAX_RECENT_MESSAGES
        {
            return Err(ServerFnError::new(
                "doucement : attends quelques minutes avant d'envoyer d'autres messages",
            ));
        }

        kumo_chat::post(state.pool(), conversation, &body).await.map_err(fail)?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = body;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Entrance tests
// ---------------------------------------------------------------------------

/// The caller, if they hold a Bureau office.
#[cfg(feature = "ssr")]
async fn require_bureau(state: &crate::state::AppState) -> Result<uuid::Uuid, ServerFnError> {
    let user_id = ctx::current_user_id(state)
        .await
        .ok_or_else(|| ServerFnError::new("connecte-toi d'abord"))?;
    let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    if authority.can(gamecloud_shared::roles::Action::AccessAdminPanel) {
        Ok(user_id)
    } else {
        Err(ServerFnError::new("réservé au Bureau"))
    }
}

#[cfg(feature = "ssr")]
fn present_test(test: &crate::db::queries::entrance::EntranceTest) -> TestItem {
    use crate::api::format_bytes;
    TestItem {
        id: test.id.to_string(),
        title: test.title.clone(),
        description: test.description.clone(),
        closes: format!("{} UTC", ctx::stamp(test.closes_at)),
        time_left: ctx::time_left(test.closes_at),
        open: test.closes_at > chrono::Utc::now(),
        subject_size: format_bytes(test.subject_size),
        submissions: test.submissions,
        applications: test.applications,
        waiting: test.waiting,
    }
}

/// A session as the public sees it: no counts.
#[cfg(feature = "ssr")]
fn present_public_test(test: &crate::db::queries::entrance::EntranceTest) -> TestItem {
    TestItem {
        submissions: 0,
        applications: 0,
        waiting: 0,
        ..present_test(test)
    }
}

#[cfg(feature = "ssr")]
fn present_work(app: &crate::db::queries::applications::Application) -> Option<HandedInWork> {
    Some(HandedInWork {
        filename: app.filename.clone()?,
        size: crate::api::format_bytes(app.size_bytes?),
        when: format!("{} UTC", ctx::stamp(app.submitted_at?)),
    })
}

/// The entrance tests page.
///
/// For the Bureau, every session with its counts. For everybody else who
/// is not a member — signed out, or signed in with Discord without being
/// on the server — the open sessions, to pre-register for. For members,
/// nothing: the page is not for them.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetTests, "/_fn")]
pub async fn get_tests() -> Result<TestsView, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::entrance;
        use gamecloud_shared::roles::Action;

        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let Some(state) = ctx::state() else {
            return Ok(TestsView::default());
        };
        let sessions = entrance::list(state.pool()).await.map_err(fail)?;
        let now = chrono::Utc::now();
        let open: Vec<TestItem> = sessions
            .iter()
            .filter(|t| t.closes_at > now)
            .map(present_public_test)
            .collect();
        let signin = TestsView {
            access: "signin".into(),
            tests: open.clone(),
            ..TestsView::default()
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(signin);
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(fail)?;
        if authority.can(Action::AccessAdminPanel) {
            return Ok(TestsView {
                access: "bureau".into(),
                tests: sessions.iter().map(present_test).collect(),
                ..TestsView::default()
            });
        }
        if crate::db::queries::users::is_member(state.pool(), user_id)
            .await
            .map_err(fail)?
        {
            return Ok(TestsView {
                access: "member".into(),
                ..TestsView::default()
            });
        }
        // Signed in with Discord but not on the server. Somebody admitted
        // through the former sign-in path still finds their invitation.
        let admission = entrance::admission(state.pool(), user_id).await.map_err(fail)?;
        return Ok(TestsView {
            access: "candidate".into(),
            tests: open,
            admitted: admission.admitted_at.is_some(),
            invite_url: admission.discord_invite_url,
        });
    }

    #[cfg(not(feature = "ssr"))]
    Ok(TestsView::default())
}

/// One open session, for its pre-registration page. Public. `None` once
/// it has closed or when it does not exist.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetOpenTest, "/_fn")]
pub async fn get_open_test(id: String) -> Result<Option<TestItem>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let Ok(id) = id.parse::<uuid::Uuid>() else {
            return Ok(None);
        };
        return match crate::db::queries::entrance::find(state.pool(), id).await {
            Ok(test) if test.closes_at > chrono::Utc::now() => Ok(Some(present_public_test(&test))),
            Ok(_) | Err(crate::error::WebError::NotFound) => Ok(None),
            Err(e) => Err(ServerFnError::new(e.to_string())),
        };
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(None)
    }
}

/// An applicant's own page, from the token in their private link. `None`
/// for an unknown or replaced link.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetApplication, "/_fn")]
pub async fn get_application(token: String) -> Result<Option<ApplicationView>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let app = match crate::db::queries::applications::find_by_token(state.pool(), &token).await {
            Ok(app) => app,
            Err(crate::error::WebError::NotFound) => return Ok(None),
            Err(e) => return Err(ServerFnError::new(e.to_string())),
        };
        let origin = state.config().public_origin.trim_end_matches('/').to_string();
        return Ok(Some(ApplicationView {
            link: format!("{origin}/candidature/{token}"),
            test_title: app.test_title.clone(),
            test_description: app.test_description.clone(),
            closes: format!("{} UTC", ctx::stamp(app.closes_at)),
            time_left: ctx::time_left(app.closes_at),
            open: app.closes_at > chrono::Utc::now(),
            subject_size: crate::api::format_bytes(app.subject_size),
            work: present_work(&app),
            status: app.status,
            full_name: app.full_name,
            discord: app.discord_username,
        }));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = token;
        Ok(None)
    }
}

/// The pre-registrations for a session. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau.
#[server(GetTestApplications, "/_fn")]
pub async fn get_test_applications(test_id: String) -> Result<Vec<ApplicationItem>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        require_bureau(&state).await?;
        let id = test_id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("test introuvable"))?;
        let rows = crate::db::queries::applications::for_test(state.pool(), id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows
            .into_iter()
            .map(|a| ApplicationItem {
                id: a.id.to_string(),
                registered: format!("{} UTC", ctx::stamp(a.created_at)),
                work: present_work(&a),
                full_name: a.full_name,
                email: a.email,
                github: a.github_username,
                discord: a.discord_username,
                motivation: a.motivation,
                status: a.status,
                comment: a.comment,
                invite_url: a.discord_invite_url,
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = test_id;
        Ok(Vec::new())
    }
}

/// Grant or refuse an applicant access to the subject. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau or the
/// request was already decided.
#[server(DecideApplicationAccess, "/_fn")]
pub async fn decide_application_access(id: String, grant: bool) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let reviewer = require_bureau(&state).await?;
        let id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("préinscription introuvable"))?;
        crate::db::queries::applications::decide_access(state.pool(), id, reviewer, grant)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (id, grant);
        Ok(())
    }
}

/// Admit or turn down an applicant on their work. Bureau only.
///
/// Admitting creates their single-use invitation to the Discord server;
/// their page then sends them there. Returns what to tell the Bureau.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau or the
/// work cannot be graded.
#[server(JudgeApplication, "/_fn")]
pub async fn judge_application(id: String, verdict: String) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::applications;

        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let reviewer = require_bureau(&state).await?;
        let id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("préinscription introuvable"))?;
        applications::judge(state.pool(), id, reviewer, &verdict)
            .await
            .map_err(fail)?;
        if verdict != "Admitted" {
            return Ok("Candidature refusée : le candidat le voit sur sa page.".into());
        }
        return Ok(match crate::services::discord::create_invite(state.config()).await {
            Some(url) => {
                applications::set_invite(state.pool(), id, &url).await.map_err(fail)?;
                "Admis. Sa page le redirige vers le serveur Discord (invitation valable une semaine)."
                    .into()
            }
            None => "Admis, mais l'invitation n'a pas pu être créée pour l'instant : \
                     sa page réessaiera quand il cliquera sur « Rejoindre le serveur »."
                .into(),
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (id, verdict);
        Ok(String::new())
    }
}

/// Give an applicant a fresh private link, for one who lost theirs. The
/// old link stops working. Bureau only; returns the full link to send.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau.
#[server(ReissueApplicationLink, "/_fn")]
pub async fn reissue_application_link(id: String) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let reviewer = require_bureau(&state).await?;
        let id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("préinscription introuvable"))?;
        let token = crate::db::queries::applications::reissue_token(state.pool(), id, reviewer)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let origin = state.config().public_origin.trim_end_matches('/').to_string();
        return Ok(format!("{origin}/candidature/{token}"));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(String::new())
    }
}

/// The work handed in for a session. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau.
#[server(GetTestSubmissions, "/_fn")]
pub async fn get_test_submissions(test_id: String) -> Result<Vec<SubmissionItem>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::api::format_bytes;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        require_bureau(&state).await?;
        let id = test_id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("test introuvable"))?;
        let rows = crate::db::queries::entrance::submissions(state.pool(), id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows
            .into_iter()
            .map(|s| SubmissionItem {
                id: s.id.to_string(),
                candidate: s.candidate_name,
                handle: s.discord_username,
                filename: s.filename,
                size: format_bytes(s.size_bytes),
                when: format!("{} UTC", ctx::stamp(s.submitted_at)),
                comment: s.comment,
                verdict: s.verdict,
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = test_id;
        Ok(Vec::new())
    }
}

/// Admit or turn down a candidate on their work. Bureau only.
///
/// Admitting creates their single-use invitation to the Discord server,
/// which they then see on their tests page. Returns what to tell the
/// Bureau member, invitation link included.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau or the
/// work is already graded.
#[server(JudgeSubmission, "/_fn")]
pub async fn judge_submission(id: String, verdict: String) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::entrance;

        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let reviewer = require_bureau(&state).await?;
        let submission = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("rendu introuvable"))?;

        let candidate = entrance::judge(state.pool(), submission, reviewer, &verdict)
            .await
            .map_err(fail)?;
        if verdict != "Admitted" {
            return Ok("Candidature refusée.".into());
        }

        let admission = entrance::admission(state.pool(), candidate).await.map_err(fail)?;
        if let Some(url) = admission.discord_invite_url {
            return Ok(format!("Admis. Son invitation existait déjà : {url}"));
        }
        return Ok(match crate::services::discord::create_invite(state.config()).await {
            Some(url) => {
                entrance::set_invite(state.pool(), candidate, &url).await.map_err(fail)?;
                format!("Admis. Invitation au serveur créée : {url} — le candidat la voit sur sa page Tests.")
            }
            None => "Admis, mais l'invitation au serveur n'a pas pu être créée : \
                     envoie-lui un lien d'invitation à la main."
                .into(),
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (id, verdict);
        Ok(String::new())
    }
}

/// Stop accepting work for a session now. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau.
#[server(CloseTest, "/_fn")]
pub async fn close_test(id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        require_bureau(&state).await?;
        let id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("test introuvable"))?;
        crate::db::queries::entrance::close_now(state.pool(), id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(())
    }
}

/// Delete a session, its subject and every piece of work. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau.
#[server(DeleteTest, "/_fn")]
pub async fn delete_test(id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        require_bureau(&state).await?;
        let id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("test introuvable"))?;
        let (subject, work) = crate::db::queries::entrance::delete(state.pool(), id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let base = &state.config().tests_dir;
        let _ = tokio::fs::remove_file(base.join("subjects").join(subject)).await;
        for stored in work {
            let _ = tokio::fs::remove_file(base.join("submissions").join(stored)).await;
        }
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(())
    }
}

/// Open a quest. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller lacks `GrantManualXp`.
#[server(OpenQuest, "/_fn")]
pub async fn open_quest(
    title: String,
    condition: String,
    target: i32,
    xp_reward: i32,
    days: i32,
) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;

        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::GrantManualXp) {
            return Err(ServerFnError::new("réservé au Bureau exécutif"));
        }

        let now = chrono::Utc::now();
        let quest = crate::db::queries::quests::NewQuest {
            title,
            description: None,
            xp_reward,
            quest_type: "Weekly".to_string(),
            condition_type: condition,
            condition_value: target,
            track: None,
            starts_at: now,
            ends_at: now + chrono::Duration::days(i64::from(days.clamp(1, 90))),
        };

        let id = crate::db::queries::quests::create(
            state.pool(),
            state.channels(),
            user_id,
            &quest,
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(id.to_string());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (title, condition, target, xp_reward, days);
        Ok(String::new())
    }
}

/// Credit somebody on a project.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right or unknown member.
#[server(AddContributor, "/_fn")]
pub async fn add_contributor(
    project_id: String,
    member: String,
    track: String,
    role: String,
) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;

        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        let id = project_id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("unknown project"))?;
        let detail = crate::db::queries::projects::detail(state.pool(), id)
            .await
            .map_err(|_| ServerFnError::new("projet introuvable"))?;
        if !crate::db::queries::projects::may_manage(&detail, user_id, &authority) {
            return Err(ServerFnError::new("seule l'équipe du projet peut créditer quelqu'un"));
        }
        if !crate::db::queries::projects::is_editable(&detail) {
            return Err(ServerFnError::new("l'équipe est figée pendant la revue"));
        }
        let target = ctx::resolve_member(&state, &member)
            .await
            .map_err(ServerFnError::new)?;

        crate::db::queries::projects::add_contributor(
            state.pool(),
            state.channels(),
            id,
            target,
            &track,
            (!role.trim().is_empty()).then_some(role.trim()),
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        crate::services::github::grant_repo_access(&state, id, target).await;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (project_id, member, track, role);
        Ok(())
    }
}

/// Appoint somebody to a track role.
///
/// # Errors
/// Returns a `ServerFnError` when the caller may not appoint in that
/// track, or the member is unknown.
#[server(AppointTrackRole, "/_fn")]
pub async fn appoint_track_role(
    member: String,
    track: String,
    role: String,
) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::{Action, Track, TrackRole};

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;

        let parsed_track =
            Track::parse(&track).ok_or_else(|| ServerFnError::new("track inconnue"))?;
        let parsed_role = match role.as_str() {
            "Lead" => TrackRole::Lead,
            "CoLead" => TrackRole::CoLead,
            "Observer" => TrackRole::Observer,
            other => return Err(ServerFnError::new(format!("rôle inconnu : {other}"))),
        };

        // Naming a Lead is executive business; a CoLead may be named by
        // the track's own Lead. The permission table already draws that
        // line, so we just pick the matching action.
        let action = if parsed_role == TrackRole::Lead {
            Action::AppointTrackLead(parsed_track)
        } else {
            Action::AppointTrackCoLead(parsed_track)
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(action) {
            return Err(ServerFnError::new(
                "vous ne pouvez pas nommer sur cette track",
            ));
        }

        let target = ctx::resolve_member(&state, &member)
            .await
            .map_err(ServerFnError::new)?;

        crate::db::queries::tracks::set_role(
            state.pool(),
            state.channels(),
            target,
            parsed_track,
            parsed_role,
        )
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        crate::db::queries::audit::record(
            state.pool(),
            Some(user_id),
            "admin.set_track_role",
            Some("user"),
            Some(target),
            serde_json::json!({ "track": parsed_track.as_str(), "role": parsed_role.as_str() }),
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (member, track, role);
        Ok(())
    }
}

/// Builds attached to a project.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetProjectFiles, "/_fn")]
pub async fn get_project_files(project_id: String) -> Result<Vec<FileItem>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::api::format_bytes;

        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        let Ok(id) = project_id.parse::<uuid::Uuid>() else {
            return Ok(Vec::new());
        };
        let Ok(detail) = crate::db::queries::projects::detail(state.pool(), id).await else {
            return Ok(Vec::new());
        };
        if member_viewer(&state).await.is_none() || !viewer_may_see(&state, &detail).await {
            return Ok(Vec::new());
        }
        let rows = crate::db::queries::files::list(state.pool(), id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(rows
            .into_iter()
            .map(|f| FileItem {
                id: f.id.to_string(),
                filename: f.filename,
                kind: f.file_type,
                size: format_bytes(f.size_bytes),
                version: f.version,
                changelog: f.changelog,
                when: ctx::day(f.uploaded_at),
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = project_id;
        Ok(Vec::new())
    }
}

// ---------------------------------------------------------------------------
// Calendar
// ---------------------------------------------------------------------------

/// The scope a stored event belongs to.
///
/// Falls back to `Bureau` when the row is somehow inconsistent: the
/// most restrictive answer is the safe one, because guessing `Association`
/// on a malformed row would put a private meeting on everybody's
/// calendar.
#[cfg(feature = "ssr")]
fn scope_of(row: &crate::db::queries::events::EventRow) -> gamecloud_shared::roles::EventScope {
    use gamecloud_shared::roles::EventScope;
    EventScope::parse(&row.audience, row.track.as_deref()).unwrap_or(EventScope::Bureau)
}

/// French label for an event kind.
///
/// Lives here rather than in the page so the label is decided once, on
/// the server, and every surface that shows an event agrees.
#[cfg(feature = "ssr")]
fn kind_label(kind: &str) -> &'static str {
    match kind {
        "Session" => "Séance",
        "Workshop" => "Atelier",
        "Jam" => "Game jam",
        "Meeting" => "Réunion",
        "Deadline" => "Échéance",
        "Showcase" => "Présentation",
        _ => "Événement",
    }
}

/// Turn a stored event into what the calendar renders.
#[cfg(feature = "ssr")]
fn present_event(
    row: &crate::db::queries::events::EventRow,
    authority: &gamecloud_shared::roles::Authority,
) -> CalendarEvent {
    use gamecloud_shared::roles::{Action, Track};

    let track = row.track.as_deref().and_then(Track::parse);
    let (starts, ends) = (gamecloud_shared::clock::local(row.starts_at), gamecloud_shared::clock::local(row.ends_at));
    let same_day = starts.date_naive() == ends.date_naive();
    let time_label = if row.ends_at == row.starts_at {
        starts.format("%H:%M").to_string()
    } else if same_day {
        format!(
            "{} – {}",
            starts.format("%H:%M"),
            ends.format("%H:%M")
        )
    } else {
        format!(
            "{} → {}",
            starts.format("%d/%m %H:%M"),
            ends.format("%d/%m %H:%M")
        )
    };

    CalendarEvent {
        id: row.id.to_string(),
        title: row.title.clone(),
        description: row.description.clone(),
        kind_label: kind_label(&row.kind).to_string(),
        kind: row.kind.clone(),
        track: row.track.clone(),
        track_emoji: track.map(|t| t.emoji().to_string()),
        audience_label: match row.audience.as_str() {
            "Bureau" => "Bureau".to_string(),
            "Track" => track.map_or_else(|| "Track".to_string(), |t| t.as_str().to_string()),
            _ => "Association".to_string(),
        },
        audience: row.audience.clone(),
        day: starts.format("%Y-%m-%d").to_string(),
        time_label,
        when_label: ctx::stamp(row.starts_at),
        location: row.location.clone(),
        xp_reward: row.xp_reward,
        attendee_count: row.attendee_count,
        cancelled: row.cancelled_at.is_some(),
        past: row.ends_at < chrono::Utc::now(),
        can_manage: authority.can(Action::ManageEvents(scope_of(row))),
    }
}

/// Parse a `YYYY-MM` month into the half-open window it covers.
///
/// Returns `None` for anything unparseable, which the caller turns into
/// the current month rather than an error — a bad query string should
/// show the calendar, not a stack trace.
#[cfg(feature = "ssr")]
fn month_window(
    month: &str,
) -> Option<(
    chrono::DateTime<chrono::Utc>,
    chrono::DateTime<chrono::Utc>,
)> {
    use chrono::{Datelike, NaiveDate};
    use gamecloud_shared::clock::from_local;

    let (year, rest) = month.split_once('-')?;
    let year: i32 = year.parse().ok()?;
    let month: u32 = rest.parse().ok()?;
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    // Adding a month by hand, because `chrono` has no calendar-aware
    // "next month" and December has to roll the year.
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)?
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)?
    };
    let _ = first.day();
    Some((
        from_local(first.and_hms_opt(0, 0, 0)?),
        from_local(next.and_hms_opt(0, 0, 0)?),
    ))
}

/// Everything on the calendar for one month.
///
/// `month` is `YYYY-MM`; anything else falls back to the current month.
/// `track` filters to one track's events plus the association-wide ones,
/// because a member looking at the Audio calendar still needs to know
/// about the general assembly.
///
/// # Errors
/// Returns a `ServerFnError` when the database is unreachable.
#[server(GetCalendar, "/_fn")]
pub async fn get_calendar(
    month: String,
    track: Option<String>,
) -> Result<Vec<CalendarEvent>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use chrono::Datelike;

        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };

        let (from, to) = month_window(&month).unwrap_or_else(|| {
            let now = chrono::Utc::now();
            month_window(&format!("{:04}-{:02}", now.year(), now.month()))
                .expect("the current month is always a valid YYYY-MM")
        });

        // The calendar is for people signed in; a visitor gets nothing
        // and the page asks them to sign in.
        let Some(viewer) = ctx::current_user_id(&state).await else {
            return Ok(Vec::new());
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), viewer)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        let sees_bureau = authority.can(gamecloud_shared::roles::Action::ManageEvents(
            gamecloud_shared::roles::EventScope::Bureau,
        ));
        let rows = crate::db::queries::events::in_window(
            state.pool(),
            from,
            to,
            track.as_deref().filter(|t| !t.is_empty()),
            sees_bureau,
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(rows.iter().map(|r| present_event(r, &authority)).collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (month, track);
        Ok(Vec::new())
    }
}

/// The next few events, for the home page.
///
/// # Errors
/// Returns a `ServerFnError` when the database is unreachable.
#[server(GetUpcoming, "/_fn")]
pub async fn get_upcoming() -> Result<Vec<CalendarEvent>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        // Like the calendar itself: nothing for a visitor.
        let Some(viewer) = ctx::current_user_id(&state).await else {
            return Ok(Vec::new());
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), viewer)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let sees_bureau = authority.can(gamecloud_shared::roles::Action::ManageEvents(
            gamecloud_shared::roles::EventScope::Bureau,
        ));
        let rows = crate::db::queries::events::upcoming(state.pool(), 5, sees_bureau)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows.iter().map(|r| present_event(r, &authority)).collect());
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

/// What the viewer may schedule.
///
/// # Errors
/// Returns a `ServerFnError` when the database is unreachable.
#[server(GetCalendarRights, "/_fn")]
pub async fn get_calendar_rights() -> Result<CalendarRights, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::{Action, EventScope, Track};

        let Some(state) = ctx::state() else {
            return Ok(CalendarRights::default());
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(CalendarRights::default());
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        let association = authority.can(Action::ManageEvents(EventScope::Association));
        let bureau = authority.can(Action::ManageEvents(EventScope::Bureau));
        let tracks: Vec<String> = Track::ALL
            .iter()
            .filter(|t| authority.can(Action::ManageEvents(EventScope::Track(**t))))
            .map(|t| t.as_str().to_string())
            .collect();

        return Ok(CalendarRights {
            any: association || bureau || !tracks.is_empty(),
            association,
            bureau,
            tracks,
        });
    }

    #[cfg(not(feature = "ssr"))]
    Ok(CalendarRights::default())
}

/// Create or update an event.
///
/// One function for both, because the form is the same one and the only
/// difference is whether the caller already has an id. `id` empty means
/// create.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right or a malformed event.
#[server(SaveEvent, "/_fn")]
pub async fn save_event(draft: EventDraft) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;

        let EventDraft {
            id,
            title,
            description,
            kind,
            track,
            audience,
            starts_at,
            ends_at,
            location,
            xp_reward,
        } = draft;

        let audience = if audience.trim().is_empty() {
            "Association".to_string()
        } else {
            audience.trim().to_string()
        };
        // A track only belongs on a track-scoped event; carrying one on a
        // Bureau meeting would violate the schema's CHECK and, worse,
        // make the meeting look public.
        let track = (audience == "Track")
            .then(|| track.trim().to_string())
            .filter(|t| !t.is_empty());
        let scope = gamecloud_shared::roles::EventScope::parse(&audience, track.as_deref())
            .ok_or_else(|| ServerFnError::new("portée invalide"))?;

        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::ManageEvents(scope)) {
            return Err(ServerFnError::new(
                "vous ne pouvez pas modifier le calendrier de cette portée",
            ));
        }

        let new = crate::db::queries::events::NewEvent {
            title,
            description: (!description.trim().is_empty()).then(|| description.clone()),
            kind,
            track,
            audience,
            starts_at: parse_local(&starts_at)?,
            ends_at: parse_local(&ends_at)?,
            location: (!location.trim().is_empty()).then(|| location.clone()),
            xp_reward,
        };

        if id.trim().is_empty() {
            let created = crate::db::queries::events::create(state.pool(), state.channels(), user_id, &new)
                .await
                .map_err(|e| ServerFnError::new(e.to_string()))?;
            return Ok(created.to_string());
        }

        let existing = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("événement inconnu"))?;

        // Re-check against the event as it *is*, not only as it is being
        // rewritten: without this, a track Lead could take over an
        // association-wide event by submitting it with their own track.
        let current = crate::db::queries::events::find(state.pool(), existing)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::ManageEvents(scope_of(&current))) {
            return Err(ServerFnError::new(
                "cet événement ne relève pas de votre portée",
            ));
        }

        crate::db::queries::events::update(state.pool(), existing, &new)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(existing.to_string());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = draft;
        Ok(String::new())
    }
}

/// Read a `datetime-local` value into an instant.
///
/// The browser sends `2026-09-16T14:00` with no zone. The association is
/// one campus in one timezone, so it is read as the time in Benin, and
/// shown back the same way (see `gamecloud_shared::clock`).
#[cfg(feature = "ssr")]
fn parse_local(raw: &str) -> Result<chrono::DateTime<chrono::Utc>, ServerFnError> {
    let raw = raw.trim();
    let naive = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S"))
        .map_err(|_| ServerFnError::new(format!("date illisible : {raw}")))?;
    Ok(gamecloud_shared::clock::from_local(naive))
}

/// Call an event off, or put it back on.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right or an unknown event.
#[server(CancelEvent, "/_fn")]
pub async fn cancel_event(id: String, cancelled: bool) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let event_id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("événement inconnu"))?;

        let current = crate::db::queries::events::find(state.pool(), event_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::ManageEvents(scope_of(&current))) {
            return Err(ServerFnError::new(
                "cet événement ne relève pas de votre portée",
            ));
        }

        crate::db::queries::events::set_cancelled(state.pool(), state.channels(), event_id, cancelled)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (id, cancelled);
        Ok(())
    }
}

/// Remove an event from the calendar.
///
/// Only possible while nobody has scanned in; after that the event can
/// be cancelled but not erased.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right, an unknown event, or an
/// event that already has attendance.
#[server(DeleteEvent, "/_fn")]
pub async fn delete_event(id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let event_id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("événement inconnu"))?;

        let current = crate::db::queries::events::find(state.pool(), event_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::ManageEvents(scope_of(&current))) {
            return Err(ServerFnError::new(
                "cet événement ne relève pas de votre portée",
            ));
        }

        crate::db::queries::events::delete(state.pool(), event_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(())
    }
}

/// Who turned up to an event.
///
/// Visible to whoever may manage the event — an attendance sheet is not
/// something every member needs to read.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right or an unknown event.
#[server(GetEventAttendees, "/_fn")]
pub async fn get_event_attendees(id: String) -> Result<Vec<EventAttendee>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let event_id = id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("événement inconnu"))?;

        let current = crate::db::queries::events::find(state.pool(), event_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::ManageEvents(scope_of(&current))) {
            return Err(ServerFnError::new("réservé aux organisateurs"));
        }

        let rows = crate::db::queries::events::attendees(state.pool(), event_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows
            .into_iter()
            .map(|a| EventAttendee {
                display_name: a.display_name,
                when: ctx::stamp(a.scanned_at),
                xp_rewarded: a.xp_rewarded,
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(Vec::new())
    }
}

/// The event, when the caller may take its attendance: the right to mint
/// its QR code, or to manage it.
#[cfg(feature = "ssr")]
async fn attendance_event(
    state: &crate::state::AppState,
    user_id: uuid::Uuid,
    event_id: &str,
) -> Result<crate::db::queries::events::EventRow, ServerFnError> {
    use gamecloud_shared::roles::Action;
    let id = event_id
        .parse::<uuid::Uuid>()
        .map_err(|_| ServerFnError::new("événement inconnu"))?;
    let event = crate::db::queries::events::find(state.pool(), id)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    if !(authority.can(Action::GenerateQrToken) || authority.can(Action::ManageEvents(scope_of(&event)))) {
        return Err(ServerFnError::new("réservé aux organisateurs de cet événement"));
    }
    Ok(event)
}

/// Every member, ticked when already present at this event.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right or an unknown event.
#[server(GetEventRoll, "/_fn")]
pub async fn get_event_roll(event_id: String) -> Result<Vec<crate::api::RollEntry>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let event = attendance_event(&state, user_id, &event_id).await?;
        let rows = crate::db::queries::qr::roll_call(state.pool(), event.id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(rows
            .into_iter()
            .map(|r| crate::api::RollEntry {
                key: r.user_id.to_string(),
                name: r.display_name,
                username: r.username,
                present: r.present,
                manual: r.manual,
            })
            .collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = event_id;
        Ok(Vec::new())
    }
}

/// Mark members present by hand, for an event that has started. They get
/// the same attendance and XP as a scan.
///
/// `members` is a comma-separated list of roll-call keys.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right, a cancelled or future
/// event, or an unreachable database.
#[server(MarkEventAttendance, "/_fn")]
pub async fn mark_event_attendance(event_id: String, members: String) -> Result<u32, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let event = attendance_event(&state, user_id, &event_id).await?;
        if event.cancelled_at.is_some() {
            return Err(ServerFnError::new("cet événement est annulé"));
        }
        if event.starts_at > chrono::Utc::now() {
            return Err(ServerFnError::new("l'événement n'a pas encore commencé"));
        }
        let ids: Vec<uuid::Uuid> = members
            .split(',')
            .filter_map(|k| k.trim().parse().ok())
            .collect();
        if ids.is_empty() {
            return Err(ServerFnError::new("coche au moins un membre"));
        }
        let marked = crate::db::queries::qr::mark_present(
            state.pool(),
            state.channels(),
            &crate::db::queries::qr::RollEvent {
                id: event.id,
                title: &event.title,
                attendance_type: crate::db::queries::events::attendance_type(&event.kind),
                xp: event.xp_reward,
                starts_at: event.starts_at,
            },
            &ids,
            user_id,
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        tracing::info!(event = %event.id, marked, "attendance marked by hand");
        return Ok(marked);
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (event_id, members);
        Err(ServerFnError::new("ssr only"))
    }
}

/// Mint a QR code for an event.
///
/// The code encodes a *link* to the scan page, not the raw token: every
/// phone camera opens a link, and almost none can hand a decoded string
/// to a web page. Firefox and Safari have no `BarcodeDetector` at all,
/// so a design that needed one would work for roughly nobody.
///
/// Generating is gated twice — on `GenerateQrToken`, and on being able
/// to manage the event in question — because the two are genuinely
/// different rights: the event managers mint codes, but a track Lead who
/// runs their own session should be able to mint one for it without
/// being handed the association's whole event calendar.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right or an unknown event.
#[server(GenerateEventQr, "/_fn")]
pub async fn generate_event_qr(
    event_id: String,
    minutes: i32,
    max_scans: Option<i32>,
) -> Result<QrTicket, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::Action;
        use qrcode::{render::svg, QrCode};

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let id = event_id
            .parse::<uuid::Uuid>()
            .map_err(|_| ServerFnError::new("événement inconnu"))?;

        let event = crate::db::queries::events::find(state.pool(), id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        if !(authority.can(Action::GenerateQrToken)
            || authority.can(Action::ManageEvents(scope_of(&event))))
        {
            return Err(ServerFnError::new(
                "vous ne pouvez pas générer de code pour cet événement",
            ));
        }
        if event.cancelled_at.is_some() {
            return Err(ServerFnError::new("cet événement est annulé"));
        }
        if let Some(max) = max_scans {
            if max <= 0 {
                return Err(ServerFnError::new("le nombre de scans doit être positif"));
            }
        }

        // Capped at a day: a code that outlives the session it admits to
        // is a code somebody can claim from home a week later.
        let ttl = u64::try_from(minutes.clamp(1, 1440)).unwrap_or(60) * 60;

        let qr_id = uuid::Uuid::new_v4();
        let attendance_type = crate::db::queries::events::attendance_type(&event.kind);
        let (token, exp) = crate::services::jwt::issue_qr(
            &state.config().jwt_secret,
            qr_id,
            &event.title,
            attendance_type,
            event.xp_reward,
            ttl,
        )
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        crate::db::queries::qr::insert_qr_token(
            state.pool(),
            &crate::db::queries::qr::NewQrToken {
                token: &token,
                event_name: &event.title,
                event_type: attendance_type,
                xp_value: event.xp_reward,
                created_by: user_id,
                expires_at: exp,
                max_scans,
                event_id: Some(id),
            },
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        let scan_url = format!(
            "{}/scan?token={}",
            state.config().public_origin.trim_end_matches('/'),
            crate::routes::qr::urlencoding(&token)
        );
        let svg = QrCode::new(&scan_url)
            .map_err(|e| ServerFnError::new(format!("qr encode: {e}")))?
            .render::<svg::Color>()
            .min_dimensions(280, 280)
            .build();

        return Ok(QrTicket {
            svg,
            scan_url,
            expires_label: ctx::stamp(exp),
            max_scans,
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (event_id, minutes, max_scans);
        Err(ServerFnError::new("ssr only"))
    }
}

// ---------------------------------------------------------------------------
// Track board
// ---------------------------------------------------------------------------

/// French label for a track role.
#[cfg(feature = "ssr")]
fn track_role_label(role: &str) -> &'static str {
    match role {
        "Lead" => "Responsable",
        "CoLead" => "Co-responsable",
        "Mentor" => "Mentor",
        "Reviewer" => "Relecteur",
        "Contributor" => "Contributeur",
        _ => "Observateur",
    }
}

/// Everything one track's page shows: its people, its projects and the
/// marks it has given, plus its own sessions.
///
/// # Errors
/// Returns a `ServerFnError` on an unknown track or an unreachable
/// database.
#[server(GetTrackBoard, "/_fn")]
pub async fn get_track_board(track: String) -> Result<TrackBoard, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::api::{TrackMemberRow, TrackProjectRow};
        use gamecloud_shared::roles::{specializations_for, Action, Authority, Track};

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let parsed = Track::parse(&track).ok_or_else(|| ServerFnError::new("track inconnue"))?;
        if member_viewer(&state).await.is_none() {
            return Err(ServerFnError::new("réservé aux membres de l'association"));
        }

        let (authority, user_id) = match ctx::current_user_id(&state).await {
            Some(id) => (
                crate::db::queries::users::load_authority(state.pool(), id)
                    .await
                    .map_err(|e| ServerFnError::new(e.to_string()))?,
                Some(id),
            ),
            None => (Authority::anonymous(), None),
        };

        let board = crate::db::queries::tracks::board(state.pool(), parsed.as_str(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

        let events = crate::db::queries::events::upcoming_for_track(
            state.pool(),
            parsed.as_str(),
            6,
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        return Ok(TrackBoard {
            id: parsed.as_str().to_string(),
            emoji: parsed.emoji().to_string(),
            color: parsed.color_hex().to_string(),
            specializations: specializations_for(parsed)
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            joined: board.my_role.is_some(),
            my_role: board.my_role.as_deref().map(|r| track_role_label(r).to_string()),
            can_review: authority.can(Action::ReviewProjectForTrack(parsed)),
            can_manage_events: authority
                .can(Action::ManageEvents(gamecloud_shared::roles::EventScope::Track(parsed))),
            total_xp: board.total_xp,
            average_score: board.average_score,
            members: board
                .members
                .into_iter()
                .map(|m| TrackMemberRow {
                    display_name: m.display_name,
                    role_label: track_role_label(&m.track_role).to_string(),
                    role: m.track_role,
                    track_xp: m.track_xp,
                    specialization: m.specialization,
                })
                .collect(),
            projects: board
                .projects
                .into_iter()
                .map(|p| TrackProjectRow {
                    id: p.id.to_string(),
                    name: p.name,
                    status: p.status,
                    verdict: p.verdict,
                    score: p.score,
                    reviewer_name: p.reviewer_name,
                    file_count: p.file_count,
                })
                .collect(),
            events: events.iter().map(|e| present_event(e, &authority)).collect(),
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = track;
        Err(ServerFnError::new("ssr only"))
    }
}


// ---------------------------------------------------------------------------
// Offices and rights
// ---------------------------------------------------------------------------

/// A platform account as the directory reads it: snowflake, handle,
/// display name, stored office, and whether they have ever signed in.
#[cfg(feature = "ssr")]
type DirectoryRow = (String, Option<String>, String, Vec<String>, bool);

/// Everybody on the Discord server, with their office and track roles.
///
/// The appointment screen's source. Discord is asked directly, so the
/// people who have never opened the platform are listed alongside those
/// who have; when Discord does not answer, the accounts the platform
/// already holds are shown rather than nothing.
///
/// # Errors
/// Returns a `ServerFnError` when the caller cannot reach the Bureau panel.
#[server(GetDirectory, "/_fn")]
pub async fn get_directory() -> Result<Vec<DirectoryEntry>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use gamecloud_shared::roles::{Action, BureauRole, Track, TrackRole};
        use std::collections::HashMap;

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::AccessAdminPanel) {
            return Err(ServerFnError::new("réservé au Bureau"));
        }

        let accounts: Vec<DirectoryRow> = sqlx::query_as(
            "SELECT discord_id, discord_username, \
                    member_display_name(current_title, discord_global_name, discord_username, discord_id), \
                    offices, (avatar_url IS NOT NULL OR last_activity_at IS NOT NULL) \
               FROM users",
        )
        .fetch_all(state.pool())
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        let led: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT u.discord_id, m.track, m.track_role FROM track_memberships m \
               JOIN users u ON u.id = m.user_id \
              WHERE m.left_at IS NULL AND m.track_role IN ('Lead', 'CoLead')",
        )
        .fetch_all(state.pool())
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        let mut roles: HashMap<String, Vec<String>> = HashMap::new();
        for (id, track, role) in led {
            let role = if role == "Lead" { TrackRole::Lead } else { TrackRole::CoLead };
            let track = Track::parse(&track).map_or(track.clone(), |t| t.as_str().to_string());
            roles.entry(id).or_default().push(format!("{} · {track}", role.title_fr()));
        }
        let known: HashMap<String, DirectoryRow> =
            accounts.into_iter().map(|r| (r.0.clone(), r)).collect();

        // Every office, in the protocol order they are stored in.
        let label = |stored: &[String]| {
            let all: Vec<String> = stored
                .iter()
                .filter_map(|o| BureauRole::parse(o))
                .map(|b| format!("{} — {}", gamecloud_shared::roles::undecorated(b.title()), b.plain()))
                .collect();
            (!all.is_empty()).then(|| all.join(" · "))
        };

        let mut out: Vec<DirectoryEntry> =
            match crate::services::discord::list_guild_members(state.config()).await {
                Some(members) => members
                    .into_iter()
                    .map(|m| {
                        let acc = known.get(&m.id);
                        DirectoryEntry {
                            display_name: acc.map_or_else(
                                || m.global_name.clone().unwrap_or_else(|| m.username.clone()),
                                |a| a.2.clone(),
                            ),
                            bureau_role: acc.and_then(|a| a.3.first().cloned()),
                            bureau_label: acc.and_then(|a| label(&a.3)),
                            track_roles: roles.get(&m.id).cloned().unwrap_or_default(),
                            signed_in: acc.is_some_and(|a| a.4),
                            username: m.username,
                            discord_id: m.id,
                        }
                    })
                    .collect(),
                None => known
                    .values()
                    .map(|a| DirectoryEntry {
                        discord_id: a.0.clone(),
                        username: a.1.clone().unwrap_or_else(|| a.0.clone()),
                        display_name: a.2.clone(),
                        bureau_role: a.3.first().cloned(),
                        bureau_label: label(&a.3),
                        track_roles: roles.get(&a.0).cloned().unwrap_or_default(),
                        signed_in: a.4,
                    })
                    .collect(),
            };
        // Office holders first, in the order the Bureau is listed, then
        // everybody else by name.
        let rank = |e: &DirectoryEntry| {
            e.bureau_role
                .as_deref()
                .and_then(BureauRole::parse)
                .and_then(|b| BureauRole::ALL.iter().position(|x| *x == b))
                .unwrap_or(usize::MAX)
        };
        out.sort_by(|a, b| {
            rank(a)
                .cmp(&rank(b))
                .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
        });
        return Ok(out);
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

/// Give somebody a Bureau office, or take one away.
///
/// Offices accumulate: `add` gives this one on top of any others, and
/// removing takes away only this one. The member is told privately,
/// their Discord roles follow through the bot, and their rights follow
/// on their next page load — the authority is rebuilt from the database
/// on every request, so there is nothing else to refresh.
///
/// # Errors
/// Returns a `ServerFnError` on a missing right, an unknown office or an
/// unknown member.
#[server(AppointBureau, "/_fn")]
pub async fn appoint_bureau(
    member: String,
    role: String,
    add: bool,
) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::users::{change_offices, OfficeChange};
        use gamecloud_shared::roles::{Action, BureauRole};

        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("not signed in"))?;
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if !authority.can(Action::AssignBureauRole) {
            return Err(ServerFnError::new(
                "seuls le ou la président·e et le ou la vice-président·e nomment aux offices",
            ));
        }

        let office = BureauRole::parse(role.trim())
            .ok_or_else(|| ServerFnError::new("office inconnu"))?;
        let target = ctx::resolve_member(&state, &member)
            .await
            .map_err(ServerFnError::new)?;

        let before = crate::db::queries::users::offices_of(state.pool(), target)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if add == before.contains(&office) {
            return Ok(if add {
                format!("Déjà {} — rien à changer.", office.plain())
            } else {
                format!("N'occupe pas l'office {} — rien à retirer.", office.plain())
            });
        }

        let change = if add { OfficeChange::Add(office) } else { OfficeChange::Remove(office) };
        let now = change_offices(state.pool(), target, change)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let now_labels: Vec<String> = now.iter().map(|b| b.plain().to_string()).collect();

        let mut tx = state
            .pool()
            .begin()
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        crate::services::notifications::enqueue(
            &mut tx,
            state.channels(),
            &crate::services::notifications::Announcement::bureau_appointment(
                target,
                (office.title(), office.plain()),
                add,
                &now_labels,
            ),
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        tx.commit().await.map_err(|e| ServerFnError::new(e.to_string()))?;

        crate::db::queries::audit::record(
            state.pool(),
            Some(user_id),
            if add { "admin.add_office" } else { "admin.remove_office" },
            Some("user"),
            Some(target),
            serde_json::json!({
                "office": office.as_str(),
                "now": now.iter().map(|b| b.as_str()).collect::<Vec<_>>(),
            }),
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        // Admin of the GitHub organisation while in the Bureau, plain
        // member otherwise.
        crate::services::github::sync_member(&state, target, true);

        let holds = if now_labels.is_empty() {
            "aucun office".to_string()
        } else {
            now_labels.join(" · ")
        };
        return Ok(if add {
            format!("{} ajouté. Offices désormais : {holds}.", office.plain())
        } else {
            format!("{} retiré. Offices désormais : {holds}.", office.plain())
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (member, role, add);
        Ok(String::new())
    }
}

/// What the signed-in member may do, and why.
///
/// # Errors
/// Returns a `ServerFnError` when the database is unreachable.
#[server(GetMyRights, "/_fn")]
pub async fn get_my_rights() -> Result<Vec<gamecloud_shared::roles::Right>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let Some(state) = ctx::state() else {
            return Ok(Vec::new());
        };
        let Some(user_id) = ctx::current_user_id(&state).await else {
            return Ok(Vec::new());
        };
        let authority = crate::db::queries::users::load_authority(state.pool(), user_id)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(authority.rights());
    }

    #[cfg(not(feature = "ssr"))]
    Ok(Vec::new())
}

// ---------------------------------------------------------------------------
// Involvement
// ---------------------------------------------------------------------------

/// What would raise a month's score most, in plain words.
#[cfg(feature = "ssr")]
fn involvement_hints(b: &gamecloud_shared::involvement::Breakdown) -> Vec<String> {
    use gamecloud_shared::involvement::{HELP_MAX, PRESENCE_MAX, PRODUCTION_MAX, REGULARITY_MAX};
    let mut gaps: Vec<(u32, &str)> = vec![
        (PRODUCTION_MAX - b.production, "Produis : pousse du code, contribue à un projet, publie, partage un fichier ou une ressource."),
        (REGULARITY_MAX - b.regularity, "Sois régulier : un peu d'activité sur plus de jours compte davantage qu'un gros coup isolé."),
        (HELP_MAX - b.help, "Entraide : relis le projet de quelqu'un ou accomplis une quête."),
    ];
    if let Some(p) = b.presence {
        gaps.push((PRESENCE_MAX - p, "Viens aux séances et scanne le QR sur place."));
    }
    gaps.sort_by(|a, z| z.0.cmp(&a.0));
    gaps.into_iter().filter(|(gap, _)| *gap > 0).take(2).map(|(_, h)| h.to_string()).collect()
}

/// A record, as the page and the sheet show it.
#[cfg(feature = "ssr")]
fn present_involvement(r: &crate::db::queries::involvement::Record) -> InvolvementView {
    use crate::api::{InvolvementAxis, InvolvementMonth};
    use gamecloud_shared::involvement::{points_to_next, HELP_MAX, PRESENCE_MAX, PRODUCTION_MAX, REGULARITY_MAX};
    use gamecloud_shared::roles::{undecorated, BureauRole};

    let current = r.current();
    let axes = current.map_or_else(Vec::new, |b| {
        vec![
            InvolvementAxis { label: "Production".into(), points: Some(b.production), max: PRODUCTION_MAX },
            InvolvementAxis { label: "Présence".into(), points: b.presence, max: PRESENCE_MAX },
            InvolvementAxis { label: "Régularité".into(), points: Some(b.regularity), max: REGULARITY_MAX },
            InvolvementAxis { label: "Entraide".into(), points: Some(b.help), max: HELP_MAX },
        ]
    });
    let mut responsibilities: Vec<String> = r
        .member
        .offices
        .iter()
        .filter_map(|o| BureauRole::parse(o))
        .map(|b| format!("{} ({})", undecorated(b.title()), b.plain()))
        .collect();
    if r.member.track_lead {
        responsibilities.push("Responsable de track".into());
    }
    if r.member.track_co_lead {
        responsibilities.push("Co-responsable de track".into());
    }
    InvolvementView {
        username: r.member.discord_username.clone().unwrap_or_default(),
        first_name: r.member.first_name.clone(),
        last_name: r.member.last_name.clone(),
        promotion: r.member.promotion.clone(),
        school_year: crate::db::queries::involvement::school_year_label(r.school_year),
        responsibilities,
        current_score: current.map(|b| b.score),
        current_level: if r.maximal { Some(5) } else { r.months.last().map(|m| m.month.level) },
        to_next: current.and_then(|b| points_to_next(b.score)),
        hints: current.map(|b| involvement_hints(&b)).unwrap_or_default(),
        axes,
        months: r
            .months
            .iter()
            .map(|m| InvolvementMonth {
                label: m.label.clone(),
                current: m.current,
                score: m.month.breakdown.score,
                level: m.month.level,
            })
            .collect(),
        floor: r.floor,
        computed_level: r.computed_level,
        forced_level: r.review.forced_level.and_then(|l| u8::try_from(l).ok()),
        force_reason: r.review.force_reason.clone(),
        remarks: r.review.remarks.clone(),
        maximal: r.maximal,
        maximal_by_name: r.member.involvement_max,
        level: r.level,
        credits: r.credits,
    }
}

/// The signed-in member's involvement and sheet. `None` when signed out.
///
/// # Errors
/// Returns a `ServerFnError` on database failure.
#[server(GetMyInvolvement, "/_fn")]
pub async fn get_my_involvement() -> Result<Option<InvolvementView>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::involvement;
        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let Some(state) = ctx::state() else { return Ok(None) };
        let Some(user_id) = ctx::current_user_id(&state).await else { return Ok(None) };
        let member = involvement::member(state.pool(), user_id).await.map_err(fail)?;
        let mut records = involvement::records(state.pool(), vec![member], chrono::Utc::now())
            .await
            .map_err(fail)?;
        return Ok(records.pop().as_ref().map(present_involvement));
    }

    #[cfg(not(feature = "ssr"))]
    Ok(None)
}

/// Save the signed-in member's name and promotion, for their sheet.
///
/// # Errors
/// Returns a `ServerFnError` when signed out or the form is invalid.
#[server(SaveMyIdentity, "/_fn")]
pub async fn save_my_identity(first_name: String, last_name: String, promotion: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let user_id = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("connecte-toi d'abord"))?;
        crate::db::queries::involvement::save_identity(state.pool(), user_id, &first_name, &last_name, &promotion)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (first_name, last_name, promotion);
        Ok(())
    }
}

/// Every member's involvement. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau.
#[server(GetInvolvementBoard, "/_fn")]
pub async fn get_involvement_board() -> Result<InvolvementBoard, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::involvement;
        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let viewer = require_bureau(&state).await?;
        let can_decide = crate::db::queries::users::load_authority(state.pool(), viewer)
            .await
            .map_err(fail)?
            .can_appoint();
        let now = chrono::Utc::now();
        let members = involvement::members(state.pool()).await.map_err(fail)?;
        let rows = involvement::records(state.pool(), members, now).await.map_err(fail)?;
        return Ok(InvolvementBoard {
            school_year: involvement::school_year_label(involvement::school_year_of(now)),
            can_decide,
            rows: rows.iter().map(present_involvement).collect(),
        });
    }

    #[cfg(not(feature = "ssr"))]
    Ok(InvolvementBoard::default())
}

/// Force a member's level for the year (0 lifts it) and write the remarks
/// printed on their sheet. President and Vice-President only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller may not decide, the member is
/// unknown, or a forced level comes without a reason.
#[server(SaveInvolvementReview, "/_fn")]
pub async fn save_involvement_review(
    username: String,
    forced_level: u8,
    reason: String,
    remarks: String,
    maximal: bool,
) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::involvement;
        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let viewer = require_bureau(&state).await?;
        let authority = crate::db::queries::users::load_authority(state.pool(), viewer).await.map_err(fail)?;
        if !authority.can_appoint() {
            return Err(ServerFnError::new("réservé au président et au vice-président"));
        }
        let target = crate::db::queries::users::find_by_reference(state.pool(), username.trim().trim_start_matches('@'))
            .await
            .map_err(fail)?
            .ok_or_else(|| ServerFnError::new(format!("aucun membre « {username} »")))?;
        let year = involvement::school_year_of(chrono::Utc::now());
        involvement::save_review(
            state.pool(),
            target,
            year,
            (forced_level > 0).then_some(forced_level),
            Some(&reason),
            Some(&remarks),
            viewer,
        )
        .await
        .map_err(fail)?;
        involvement::set_maximal(state.pool(), target, maximal, viewer).await.map_err(fail)?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (username, forced_level, reason, remarks, maximal);
        Ok(())
    }
}

/// Sheets to print: the viewer's own by default; a member's, or everyone's,
/// for the Bureau.
///
/// # Errors
/// Returns a `ServerFnError` when signed out, or when someone outside the
/// Bureau asks for another member's sheet.
#[server(GetSheets, "/_fn")]
pub async fn get_sheets(member: Option<String>, all: bool) -> Result<Vec<InvolvementView>, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::involvement;
        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let viewer = ctx::current_user_id(&state)
            .await
            .ok_or_else(|| ServerFnError::new("connecte-toi d'abord"))?;
        let wanted = member.as_deref().map(str::trim).filter(|m| !m.is_empty());
        let members = if all || wanted.is_some() {
            require_bureau(&state).await?;
            if all {
                involvement::members(state.pool()).await.map_err(fail)?
            } else {
                let name = wanted.unwrap_or_default().trim_start_matches('@');
                let id = crate::db::queries::users::find_by_reference(state.pool(), name)
                    .await
                    .map_err(fail)?
                    .ok_or_else(|| ServerFnError::new(format!("aucun membre « {name} »")))?;
                vec![involvement::member(state.pool(), id).await.map_err(fail)?]
            }
        } else {
            vec![involvement::member(state.pool(), viewer).await.map_err(fail)?]
        };
        let records = involvement::records(state.pool(), members, chrono::Utc::now()).await.map_err(fail)?;
        return Ok(records.iter().map(present_involvement).collect());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (member, all);
        Ok(Vec::new())
    }
}

// ---------------------------------------------------------------------------
// Game jams
// ---------------------------------------------------------------------------

/// The phase in words.
#[cfg(feature = "ssr")]
fn jam_phase_label(phase: gamecloud_shared::jams::Phase) -> &'static str {
    use gamecloud_shared::jams::Phase;
    match phase {
        Phase::Registration => "Inscriptions ouvertes",
        Phase::Running => "En cours",
        Phase::Voting => "Vote",
        Phase::Deliberation => "Vote clos",
        Phase::Results => "Résultats",
    }
}

#[cfg(feature = "ssr")]
fn present_jam_card(j: &crate::db::queries::jams::Jam, now: chrono::DateTime<chrono::Utc>) -> crate::api::JamCard {
    use crate::db::queries::jams::local_stamp;
    use gamecloud_shared::jams::Phase;
    let phase = j.phase(now);
    let deadline = match phase {
        Phase::Registration => Some(j.starts_at),
        Phase::Running => Some(j.ends_at),
        Phase::Voting => Some(j.voting_ends_at),
        _ => None,
    };
    crate::api::JamCard {
        id: j.id.to_string(),
        title: j.title.clone(),
        phase: phase.as_str().to_string(),
        phase_label: jam_phase_label(phase).to_string(),
        theme: phase.theme_revealed().then(|| j.theme.clone()),
        starts: local_stamp(j.starts_at),
        ends: local_stamp(j.ends_at),
        voting_ends: local_stamp(j.voting_ends_at),
        time_left: deadline.map(ctx::time_left),
        teams: j.teams,
        entries: j.entries,
    }
}

#[cfg(feature = "ssr")]
fn present_category(c: &crate::db::queries::jams::Category) -> crate::api::JamCategoryItem {
    crate::api::JamCategoryItem {
        id: c.id.to_string(),
        name: c.name.clone(),
        reward: c.reward.clone(),
        xp_reward: c.xp_reward,
        kind: c.kind.clone(),
        weight: c.weight,
    }
}

#[cfg(feature = "ssr")]
fn present_team(t: &crate::db::queries::jams::Team, mine: bool) -> crate::api::JamTeamItem {
    crate::api::JamTeamItem {
        id: t.id.to_string(),
        name: t.name.clone(),
        members: t.members.clone(),
        mine,
        entry: t.entry.as_ref().map(|e| crate::api::JamEntryItem {
            title: e.title.clone(),
            description: e.description.clone(),
            url: e.url.clone(),
            file: e.filename.as_ref().map(|f| format!("{f} ({})", crate::api::format_bytes(e.size_bytes.unwrap_or(0)))),
            when: crate::db::queries::jams::local_stamp(e.submitted_at),
        }),
    }
}

/// Each category's winner and ranking, once published; nothing before.
#[cfg(feature = "ssr")]
async fn jam_results(
    pool: &sqlx::PgPool,
    jam: &crate::db::queries::jams::Jam,
    categories: &[crate::db::queries::jams::Category],
    teams: &[crate::db::queries::jams::Team],
) -> crate::error::WebResult<Vec<crate::api::JamResult>> {
    use crate::db::queries::jams;
    if jam.results_published_at.is_none() {
        return Ok(Vec::new());
    }
    let awards = jams::awards(pool, jam.id).await?;
    let standings = jams::standings(pool, jam.id, categories, teams).await?;
    let team = |id: uuid::Uuid| teams.iter().find(|t| t.id == id);
    Ok(categories
        .iter()
        .map(|c| {
            let won = awards.get(&c.id).and_then(|(t, s)| team(*t).map(|x| (x, *s)));
            crate::api::JamResult {
                category: c.name.clone(),
                reward: c.reward.clone(),
                xp_reward: c.xp_reward,
                team: won.map(|(t, _)| t.name.clone()),
                members: won.map(|(t, _)| t.members.clone()).unwrap_or_default(),
                score: won.map(|(_, s)| format!("{s:.2} / 5").replace('.', ",")),
                ranking: standings
                    .get(&c.id)
                    .into_iter()
                    .flatten()
                    .filter(|s| s.score.is_some())
                    .filter_map(|s| team(s.entry).map(|t| format!("{} : {}", t.name, jams::score_line(s))))
                    .collect(),
            }
        })
        .collect())
}

/// Who is asking: signed in, a member, on the Bureau.
#[cfg(feature = "ssr")]
async fn jam_viewer(state: &crate::state::AppState) -> Result<(uuid::Uuid, bool, bool), ServerFnError> {
    let user = ctx::current_user_id(state)
        .await
        .ok_or_else(|| ServerFnError::new("connecte-toi d'abord"))?;
    let member = crate::db::queries::users::is_member(state.pool(), user).await.unwrap_or(false);
    let bureau = crate::db::queries::users::load_authority(state.pool(), user)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?
        .can(gamecloud_shared::roles::Action::AccessAdminPanel);
    Ok((user, member, bureau))
}

#[cfg(feature = "ssr")]
fn parse_id(raw: &str) -> Result<uuid::Uuid, ServerFnError> {
    raw.parse::<uuid::Uuid>().map_err(|_| ServerFnError::new("introuvable"))
}

/// Every jam. Members and the Bureau.
///
/// # Errors
/// Returns a `ServerFnError` when signed out.
#[server(GetJams, "/_fn")]
pub async fn get_jams() -> Result<JamsView, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let (_, is_member, can_organise) = jam_viewer(&state).await?;
        if !is_member && !can_organise {
            return Ok(JamsView::default());
        }
        let now = chrono::Utc::now();
        let jams = crate::db::queries::jams::list(state.pool())
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(JamsView {
            is_member,
            can_organise,
            jams: jams.iter().map(|j| present_jam_card(j, now)).collect(),
        });
    }

    #[cfg(not(feature = "ssr"))]
    Ok(JamsView::default())
}

/// One jam, as the viewer sees it.
///
/// # Errors
/// Returns a `ServerFnError` when signed out, not a member or the jam is unknown.
#[server(GetJam, "/_fn")]
pub async fn get_jam(id: String) -> Result<JamView, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::api::{JamScore, JurorItem};
        use crate::db::queries::jams;
        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let (viewer, is_member, can_organise) = jam_viewer(&state).await?;
        if !is_member && !can_organise {
            return Err(ServerFnError::new("les game jams sont réservées aux membres"));
        }
        let id = parse_id(&id)?;
        let pool = state.pool();
        let jam = jams::find(pool, id).await.map_err(fail)?;
        let now = chrono::Utc::now();
        let categories = jams::categories(pool, id).await.map_err(fail)?;
        let teams = jams::teams(pool, id).await.map_err(fail)?;
        let mine = jams::team_of(pool, id, viewer).await.map_err(fail)?;
        let my_scores = jams::my_votes(pool, id, viewer).await.map_err(fail)?;
        // Slides often give the theme away: before the start, the Bureau only.
        let support = if can_organise || jam.phase(now).theme_revealed() {
            jams::support(pool, id)
                .await
                .map_err(fail)?
                .map(|s| format!("{} ({})", s.filename, crate::api::format_bytes(s.size_bytes)))
        } else {
            None
        };
        let results = jam_results(pool, &jam, &categories, &teams).await.map_err(fail)?;
        let jurors = jams::jurors(pool, id).await.map_err(fail)?;
        let judged = categories.iter().filter(|c| c.kind() == gamecloud_shared::jams::CategoryKind::Judged).count();
        let expected = judged * teams.iter().filter(|t| t.entry.is_some()).count();
        return Ok(JamView {
            card: present_jam_card(&jam, now),
            description: jam.description.clone(),
            rules: jam.rules.clone(),
            support,
            max_team_size: jam.max_team_size,
            participation_xp: jam.participation_xp,
            categories: categories.iter().map(present_category).collect(),
            jury_size: jurors.iter().filter(|r| r.accepted_at.is_some()).count(),
            jurors: if can_organise {
                jurors
                    .into_iter()
                    .map(|r| JurorItem {
                        id: r.id.to_string(),
                        link: format!("{}/jury/{}", state.config().public_origin.trim_end_matches('/'), r.token),
                        name: r.name,
                        accepted: r.accepted_at.map(jams::local_stamp),
                        progress: format!("{} notes sur {expected}", r.scores),
                    })
                    .collect()
            } else {
                Vec::new()
            },
            teams: teams.iter().map(|t| present_team(t, mine == Some(t.id))).collect(),
            is_member,
            can_organise,
            my_scores: my_scores
                .into_iter()
                .map(|((t, c), score)| JamScore { team_id: t.to_string(), category_id: c.to_string(), score })
                .collect(),
            results,
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(JamView::default())
    }
}

/// Open a jam. Bureau only. `categories` is one per line: "Nom | récompense | XP | poids".
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau or the jam is invalid.
#[allow(clippy::too_many_arguments)]
#[server(CreateJam, "/_fn")]
pub async fn create_jam(
    title: String,
    description: String,
    rules: String,
    theme: String,
    starts: String,
    ends: String,
    voting_ends: String,
    max_team_size: i16,
    participation_xp: i32,
    categories: String,
) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::jams::{create, NewJam};
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let by = require_bureau(&state).await?;
        let mut cats = Vec::new();
        for line in categories.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let mut parts = line.split('|').map(str::trim);
            let name = parts.next().unwrap_or_default().to_string();
            let reward = parts.next().filter(|r| !r.is_empty()).map(str::to_string);
            let xp = match parts.next() {
                Some(x) if !x.is_empty() => x
                    .trim_end_matches("XP")
                    .trim()
                    .parse::<i32>()
                    .map_err(|_| ServerFnError::new(format!("l'XP de « {name} » doit être un nombre")))?,
                _ => 200,
            };
            let weight = match parts.next() {
                Some(w) if !w.is_empty() => w
                    .trim_end_matches('%')
                    .trim()
                    .parse::<i16>()
                    .map_err(|_| ServerFnError::new(format!("le poids de « {name} » doit être un nombre")))?,
                _ => 1,
            };
            cats.push((name, reward, xp, weight));
        }
        let new = NewJam {
            title,
            description: Some(description),
            rules: Some(rules),
            theme,
            starts_at: parse_local(&starts)?,
            ends_at: parse_local(&ends)?,
            voting_ends_at: parse_local(&voting_ends)?,
            max_team_size,
            participation_xp,
            categories: cats,
        };
        let id = create(state.pool(), state.channels(), &new, by)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(id.to_string());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (title, description, rules, theme, starts, ends, voting_ends, max_team_size, participation_xp, categories);
        Ok(String::new())
    }
}

/// Delete a jam that has not started. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau or it started.
#[server(DeleteJam, "/_fn")]
pub async fn delete_jam(id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let by = require_bureau(&state).await?;
        let files = crate::db::queries::jams::delete(state.pool(), parse_id(&id)?, by)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let dir = state.config().shares_dir.join("jams");
        for f in files {
            let _ = tokio::fs::remove_file(dir.join(f)).await;
        }
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(())
    }
}

/// Remove the slides of a jam. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau or there are none.
#[server(DeleteJamSupport, "/_fn")]
pub async fn delete_jam_support(id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let by = require_bureau(&state).await?;
        let stored = crate::db::queries::jams::remove_support(state.pool(), parse_id(&id)?, by)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        let _ = tokio::fs::remove_file(state.config().shares_dir.join("jams").join(stored)).await;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(())
    }
}

/// Register a team for a jam, with the caller in it.
///
/// # Errors
/// Returns a `ServerFnError` when teams are closed or the caller is in one.
#[server(CreateJamTeam, "/_fn")]
pub async fn create_jam_team(jam_id: String, name: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let (user, _, _) = jam_viewer(&state).await?;
        crate::db::queries::jams::create_team(state.pool(), parse_id(&jam_id)?, &name, user)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (jam_id, name);
        Ok(())
    }
}

/// Register a member for a jam in their name. Bureau only. Anybody on the
/// Discord server can be, even if they never opened the platform.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau, teams are
/// closed or the person cannot be registered.
#[server(EnrolInJam, "/_fn")]
pub async fn enrol_in_jam(jam_id: String, member: String, team: String) -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let by = require_bureau(&state).await?;
        let jam_id = parse_id(&jam_id)?;
        let target = ctx::resolve_member(&state, &member).await.map_err(ServerFnError::new)?;
        let (username, team) = crate::db::queries::jams::enrol(state.pool(), jam_id, target, &team, by)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(format!("Inscription faite : @{username}, équipe « {team} »."));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (jam_id, member, team);
        Ok(String::new())
    }
}

/// Add a member to the caller's team, by Discord username.
///
/// # Errors
/// Returns a `ServerFnError` when the team is full or the person cannot join.
#[server(AddJamMember, "/_fn")]
pub async fn add_jam_member(jam_id: String, username: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let (user, _, _) = jam_viewer(&state).await?;
        crate::db::queries::jams::add_member(state.pool(), parse_id(&jam_id)?, user, username.trim().trim_start_matches('@'))
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (jam_id, username);
        Ok(())
    }
}

/// Leave one's team for a jam.
///
/// # Errors
/// Returns a `ServerFnError` once teams are closed.
#[server(LeaveJamTeam, "/_fn")]
pub async fn leave_jam_team(jam_id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let (user, _, _) = jam_viewer(&state).await?;
        let file = crate::db::queries::jams::leave(state.pool(), parse_id(&jam_id)?, user)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        if let Some(f) = file {
            let _ = tokio::fs::remove_file(state.config().shares_dir.join("jams").join(f)).await;
        }
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = jam_id;
        Ok(())
    }
}

/// Invite somebody on a jam's special jury. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau, without a
/// name or once the vote is closed.
#[server(InviteJuror, "/_fn")]
pub async fn invite_juror(jam_id: String, name: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let by = require_bureau(&state).await?;
        return crate::db::queries::jams::invite_juror(state.pool(), parse_id(&jam_id)?, &name, by)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (jam_id, name);
        Ok(())
    }
}

/// Take somebody off the special jury, with their scores. Bureau only.
///
/// # Errors
/// Returns a `ServerFnError` when the caller is not in the Bureau or the vote
/// is closed.
#[server(RemoveJuror, "/_fn")]
pub async fn remove_juror(id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let by = require_bureau(&state).await?;
        return crate::db::queries::jams::remove_juror(state.pool(), parse_id(&id)?, by)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = id;
        Ok(())
    }
}

/// A special juror's page. No account: the link is the key.
///
/// # Errors
/// Returns a `ServerFnError` for an unknown link.
#[server(GetJury, "/_fn")]
pub async fn get_jury(token: String) -> Result<crate::api::JuryView, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use crate::db::queries::jams;
        use gamecloud_shared::jams::Phase;
        let fail = |e: crate::error::WebError| ServerFnError::new(e.to_string());
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let pool = state.pool();
        let juror = jams::juror_by_token(pool, &token).await.map_err(|_| {
            ServerFnError::new("cette invitation n'est plus valable : demande un nouveau lien au Bureau")
        })?;
        let jam = jams::find(pool, juror.jam_id).await.map_err(fail)?;
        let now = chrono::Utc::now();
        let categories = jams::categories(pool, jam.id).await.map_err(fail)?;
        let teams = jams::teams(pool, jam.id).await.map_err(fail)?;
        let open = juror.accepted_at.is_some() && !matches!(jam.phase(now), Phase::Registration | Phase::Running);
        return Ok(crate::api::JuryView {
            card: present_jam_card(&jam, now),
            accepted: juror.accepted_at.is_some(),
            description: jam.description.clone(),
            categories: categories.iter().map(present_category).collect(),
            games: if open {
                teams.iter().filter(|t| t.entry.is_some()).map(|t| present_team(t, false)).collect()
            } else {
                Vec::new()
            },
            scores: jams::jury_scores(pool, juror.id)
                .await
                .map_err(fail)?
                .into_iter()
                .map(|(t, c, score)| crate::api::JamScore {
                    team_id: t.to_string(),
                    category_id: c.to_string(),
                    score: u8::try_from(score).unwrap_or(0),
                })
                .collect(),
            results: jam_results(pool, &jam, &categories, &teams).await.map_err(fail)?,
            name: juror.name,
        });
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = token;
        Ok(crate::api::JuryView::default())
    }
}

/// A special juror confirms their place.
///
/// # Errors
/// Returns a `ServerFnError` for an unknown link.
#[server(AcceptJury, "/_fn")]
pub async fn accept_jury(token: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        return crate::db::queries::jams::accept_jury(state.pool(), &token)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = token;
        Ok(())
    }
}

/// A special juror scores a game, 1 to 5.
///
/// # Errors
/// Returns a `ServerFnError` outside the vote or before confirming.
#[server(JuryVote, "/_fn")]
pub async fn jury_vote(token: String, team_id: String, category_id: String, score: u8) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        return crate::db::queries::jams::jury_vote(state.pool(), &token, parse_id(&team_id)?, parse_id(&category_id)?, score)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()));
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (token, team_id, category_id, score);
        Ok(())
    }
}

/// Score a game in a category, 1 to 5, as a member.
///
/// # Errors
/// Returns a `ServerFnError` outside the vote or for one's own game.
#[server(VoteJam, "/_fn")]
pub async fn vote_jam(jam_id: String, team_id: String, category_id: String, score: u8) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let (user, _, _) = jam_viewer(&state).await?;
        crate::db::queries::jams::vote(
            state.pool(),
            parse_id(&jam_id)?,
            parse_id(&team_id)?,
            parse_id(&category_id)?,
            user,
            score,
        )
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = (jam_id, team_id, category_id, score);
        Ok(())
    }
}

/// Publish a jam's results. Bureau only, once the vote is closed.
///
/// # Errors
/// Returns a `ServerFnError` before the vote closes or when already published.
#[server(PublishJam, "/_fn")]
pub async fn publish_jam(jam_id: String) -> Result<(), ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        let state = ctx::state().ok_or_else(|| ServerFnError::new("no request context"))?;
        let by = require_bureau(&state).await?;
        crate::db::queries::jams::publish(state.pool(), state.channels(), parse_id(&jam_id)?, by)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        return Ok(());
    }

    #[cfg(not(feature = "ssr"))]
    {
        let _ = jam_id;
        Ok(())
    }
}
