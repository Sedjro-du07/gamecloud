//! Internal game jams — teams, entries, votes and results.
//!
//! The phases and the way winners are decided live in
//! `gamecloud_shared::jams`; this module checks every rule against the
//! database: one team per person per jam, the team size, a phase that
//! allows the action, no vote for one's own team, results published once.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use gamecloud_shared::{
    jams::{crowns_champion, order, overall, standing, CategoryKind, Part, Phase, Standing, Vote, MIN_RATED_GAMES},
    roles::SpecialBadge,
    xp::XpSource,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::DiscordChannels,
    db::queries::{audit, xp},
    error::{WebError, WebResult},
    services::notifications::{self, Announcement},
};

/// A jam.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Jam {
    /// Row id.
    pub id: Uuid,
    /// Title.
    pub title: String,
    /// What it is about.
    pub description: Option<String>,
    /// Rules.
    pub rules: Option<String>,
    /// Theme, revealed when it starts.
    pub theme: String,
    /// Start: the theme is revealed.
    pub starts_at: DateTime<Utc>,
    /// Submissions close.
    pub ends_at: DateTime<Utc>,
    /// Voting closes.
    pub voting_ends_at: DateTime<Utc>,
    /// Largest team.
    pub max_team_size: i16,
    /// XP for everybody who handed in a game.
    pub participation_xp: i32,
    /// Games handed in or replaced after this are late.
    pub late_after: Option<DateTime<Utc>>,
    /// Percent taken off a late game's final score.
    pub late_penalty: i16,
    /// Participation XP for a late game, instead of `participation_xp`.
    pub late_xp: Option<i32>,
    /// When the results were published.
    pub results_published_at: Option<DateTime<Utc>>,
    /// Teams registered.
    pub teams: i64,
    /// Games handed in.
    pub entries: i64,
}

impl Jam {
    /// Whether a game handed in at `at` is late.
    #[must_use]
    pub fn is_late(&self, at: DateTime<Utc>) -> bool {
        self.late_after.is_some_and(|after| at > after)
    }

    /// Whether `team`'s game is late.
    #[must_use]
    pub fn late_team(&self, team: &Team) -> bool {
        team.entry.as_ref().is_some_and(|e| self.is_late(e.submitted_at))
    }

    /// Where the jam stands at `now`.
    #[must_use]
    pub fn phase(&self, now: DateTime<Utc>) -> Phase {
        Phase::at(
            now.timestamp(),
            self.starts_at.timestamp(),
            self.ends_at.timestamp(),
            self.voting_ends_at.timestamp(),
            self.results_published_at.is_some(),
        )
    }
}

const SELECT_JAM: &str = r#"
    SELECT j.id, j.title, j.description, j.rules, j.theme, j.starts_at, j.ends_at,
           j.voting_ends_at, j.max_team_size, j.participation_xp, j.late_after, j.late_penalty, j.late_xp,
           j.results_published_at,
           (SELECT COUNT(*) FROM jam_teams t WHERE t.jam_id = j.id) AS teams,
           (SELECT COUNT(*) FROM jam_entries e WHERE e.jam_id = j.id) AS entries
      FROM game_jams j
"#;

/// Every jam, the latest first.
///
/// # Errors
/// Propagates database errors.
pub async fn list(pool: &PgPool) -> WebResult<Vec<Jam>> {
    Ok(sqlx::query_as::<_, Jam>(&format!("{SELECT_JAM} ORDER BY j.starts_at DESC LIMIT 100"))
        .fetch_all(pool)
        .await?)
}

/// One jam.
///
/// # Errors
/// `NotFound` when it does not exist.
pub async fn find(pool: &PgPool, id: Uuid) -> WebResult<Jam> {
    sqlx::query_as::<_, Jam>(&format!("{SELECT_JAM} WHERE j.id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(WebError::NotFound)
}

/// A reward category.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Category {
    /// Row id.
    pub id: Uuid,
    /// "Meilleur jeu".
    pub name: String,
    /// What the winners receive besides XP.
    pub reward: Option<String>,
    /// XP for each member of the winning team.
    pub xp_reward: i32,
    /// How it is decided, as stored.
    pub kind: String,
    /// Its share of the overall category.
    pub weight: i16,
}

impl Category {
    /// How it is decided.
    #[must_use]
    pub fn kind(&self) -> CategoryKind {
        CategoryKind::parse(&self.kind)
    }
}

/// A jam's categories, in the Bureau's order.
///
/// # Errors
/// Propagates database errors.
pub async fn categories(pool: &PgPool, jam_id: Uuid) -> WebResult<Vec<Category>> {
    Ok(sqlx::query_as::<_, Category>(
        "SELECT id, name, reward, xp_reward, kind, weight FROM jam_categories WHERE jam_id = $1 ORDER BY position",
    )
    .bind(jam_id)
    .fetch_all(pool)
    .await?)
}

/// A jam about to be opened.
#[derive(Debug, Clone)]
pub struct NewJam {
    /// Title.
    pub title: String,
    /// What it is about.
    pub description: Option<String>,
    /// Rules.
    pub rules: Option<String>,
    /// Theme, hidden until the start.
    pub theme: String,
    /// Start.
    pub starts_at: DateTime<Utc>,
    /// Submissions close.
    pub ends_at: DateTime<Utc>,
    /// Voting closes.
    pub voting_ends_at: DateTime<Utc>,
    /// Largest team.
    pub max_team_size: i16,
    /// XP for everybody who hands in a game.
    pub participation_xp: i32,
    /// Categories: name, reward, XP, weight in the overall one.
    pub categories: Vec<(String, Option<String>, i32, i16)>,
}

fn invalid<T>(message: &str) -> WebResult<T> {
    Err(WebError::Validation(message.to_string()))
}

/// Check a jam before it is opened.
///
/// # Errors
/// `Validation` describing the first problem, in French.
pub fn validate(new: &NewJam, now: DateTime<Utc>) -> WebResult<()> {
    let title = new.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return invalid("donne un titre à la jam (120 caractères maximum)");
    }
    let theme = new.theme.trim();
    if theme.is_empty() || theme.chars().count() > 200 {
        return invalid("indique le thème (200 caractères maximum) : il restera caché jusqu'au début");
    }
    if new.starts_at <= now {
        return invalid("le début doit être dans le futur");
    }
    if new.ends_at <= new.starts_at {
        return invalid("la fin des rendus doit venir après le début");
    }
    if new.voting_ends_at <= new.ends_at {
        return invalid("la fin du vote doit venir après la fin des rendus");
    }
    if !(1..=10).contains(&new.max_team_size) {
        return invalid("une équipe compte de 1 à 10 personnes");
    }
    if !(0..=1000).contains(&new.participation_xp) {
        return invalid("l'XP de participation va de 0 à 1000");
    }
    if new.categories.is_empty() {
        return invalid("ajoute au moins une catégorie de récompense");
    }
    let mut seen = std::collections::HashSet::new();
    for (name, _, xp, weight) in &new.categories {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return invalid("chaque catégorie a un nom (60 caractères maximum)");
        }
        if !seen.insert(name.to_lowercase()) {
            return invalid("deux catégories portent le même nom");
        }
        if !(0..=2000).contains(xp) {
            return invalid("l'XP d'une catégorie va de 0 à 2000");
        }
        if !(0..=100).contains(weight) {
            return invalid("le poids d'une catégorie va de 0 à 100");
        }
    }
    if !new.categories.iter().any(|c| CategoryKind::of_name(&c.0) == CategoryKind::Judged) {
        return invalid("ajoute au moins une catégorie à noter : « Meilleur jeu » se calcule à partir des autres");
    }
    Ok(())
}

/// Open a jam and announce it.
///
/// # Errors
/// `Validation` for an invalid jam.
pub async fn create(pool: &PgPool, channels: DiscordChannels, new: &NewJam, by: Uuid) -> WebResult<Uuid> {
    validate(new, Utc::now())?;
    let mut tx = pool.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO game_jams (title, description, rules, theme, starts_at, ends_at, voting_ends_at,
                               max_team_size, participation_xp, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING id
        "#,
    )
    .bind(new.title.trim())
    .bind(new.description.as_deref().map(str::trim).filter(|d| !d.is_empty()))
    .bind(new.rules.as_deref().map(str::trim).filter(|r| !r.is_empty()))
    .bind(new.theme.trim())
    .bind(new.starts_at)
    .bind(new.ends_at)
    .bind(new.voting_ends_at)
    .bind(new.max_team_size)
    .bind(new.participation_xp)
    .bind(by)
    .fetch_one(&mut *tx)
    .await?;
    for (position, (name, reward, xp_reward, weight)) in new.categories.iter().enumerate() {
        sqlx::query(
            "INSERT INTO jam_categories (jam_id, name, reward, xp_reward, position, kind, weight) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(name.trim())
        .bind(reward.as_deref().map(str::trim).filter(|r| !r.is_empty()))
        .bind(xp_reward)
        .bind(i16::try_from(position).unwrap_or(i16::MAX))
        .bind(CategoryKind::of_name(name).as_str())
        .bind(weight)
        .execute(&mut *tx)
        .await?;
    }
    audit::record_in_tx(&mut tx, Some(by), "jam.created", Some("game_jam"), Some(id), serde_json::json!({ "title": new.title.trim() })).await?;
    notifications::enqueue(
        &mut tx,
        channels,
        &Announcement::jam(
            "🎮 Nouvelle game jam",
            format!(
                "**{}**\nDébut le {} : le thème sera dévoilé à ce moment-là. Inscris ton équipe sur la plateforme, page Game jams.",
                new.title.trim(),
                local_stamp(new.starts_at)
            ),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// A moment as the page shows it: the time in Benin, as the organiser typed it.
#[must_use]
pub fn local_stamp(at: DateTime<Utc>) -> String {
    gamecloud_shared::clock::local(at).format("%d/%m/%Y à %H:%M").to_string()
}

/// Delete a jam that has not started. Returns the stored files to remove.
///
/// # Errors
/// `Validation` once it has started; `NotFound` when it does not exist.
pub async fn delete(pool: &PgPool, id: Uuid, by: Uuid) -> WebResult<Vec<String>> {
    let jam = find(pool, id).await?;
    if jam.phase(Utc::now()) != Phase::Registration {
        return invalid("une jam commencée ne se supprime plus");
    }
    let mut tx = pool.begin().await?;
    let files: Vec<String> = sqlx::query_scalar(
        "SELECT storage_name FROM jam_entries WHERE jam_id = $1 AND storage_name IS NOT NULL \
         UNION ALL SELECT storage_name FROM jam_supports WHERE jam_id = $1",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM game_jams WHERE id = $1").bind(id).execute(&mut *tx).await?;
    audit::record_in_tx(&mut tx, Some(by), "jam.deleted", Some("game_jam"), Some(id), serde_json::json!({ "title": jam.title })).await?;
    tx.commit().await?;
    Ok(files)
}

/// A team, its members and its game.
#[derive(Debug, Clone)]
pub struct Team {
    /// Row id.
    pub id: Uuid,
    /// Name.
    pub name: String,
    /// Members' Discord usernames.
    pub members: Vec<String>,
    /// Members' accounts.
    pub member_ids: Vec<Uuid>,
    /// The game handed in, if any.
    pub entry: Option<Entry>,
}

/// A game handed in.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Entry {
    /// Title.
    pub title: String,
    /// What it is.
    pub description: Option<String>,
    /// A link to play or download it.
    pub url: Option<String>,
    /// The file, if one was uploaded.
    pub filename: Option<String>,
    /// Its size.
    pub size_bytes: Option<i64>,
    /// Name it is stored under.
    pub storage_name: Option<String>,
    /// When it was (last) handed in.
    pub submitted_at: DateTime<Utc>,
}

/// A team's game, as read back with its team.
#[derive(sqlx::FromRow)]
struct EntryRow {
    team_id: Uuid,
    #[sqlx(flatten)]
    entry: Entry,
}

/// A jam's teams, those that handed in first first, then the others.
///
/// # Errors
/// Propagates database errors.
pub async fn teams(pool: &PgPool, jam_id: Uuid) -> WebResult<Vec<Team>> {
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, name FROM jam_teams WHERE jam_id = $1 ORDER BY created_at")
            .bind(jam_id)
            .fetch_all(pool)
            .await?;
    let members: Vec<(Uuid, Uuid, Option<String>)> = sqlx::query_as(
        "SELECT m.team_id, u.id, u.discord_username FROM jam_team_members m JOIN users u ON u.id = m.user_id \
          WHERE m.jam_id = $1 ORDER BY m.joined_at",
    )
    .bind(jam_id)
    .fetch_all(pool)
    .await?;
    let entries: Vec<EntryRow> = sqlx::query_as(
        "SELECT team_id, title, description, url, filename, size_bytes, storage_name, submitted_at \
           FROM jam_entries WHERE jam_id = $1",
    )
    .bind(jam_id)
    .fetch_all(pool)
    .await?;
    let mut entries: HashMap<Uuid, Entry> = entries.into_iter().map(|r| (r.team_id, r.entry)).collect();
    let mut teams: Vec<Team> = rows
        .into_iter()
        .map(|(id, name)| {
            let mine: Vec<&(Uuid, Uuid, Option<String>)> = members.iter().filter(|m| m.0 == id).collect();
            Team {
                id,
                name,
                members: mine.iter().map(|m| m.2.clone().unwrap_or_default()).collect(),
                member_ids: mine.iter().map(|m| m.1).collect(),
                entry: entries.remove(&id),
            }
        })
        .collect();
    teams.sort_by_key(|t| t.entry.as_ref().map_or((1, None), |e| (0, Some(e.submitted_at))));
    Ok(teams)
}

async fn require_member(pool: &PgPool, user_id: Uuid) -> WebResult<()> {
    if crate::db::queries::users::is_member(pool, user_id).await? {
        Ok(())
    } else {
        invalid("les game jams sont réservées aux membres de l'association")
    }
}

/// The team a member is in for a jam, if any.
///
/// # Errors
/// Propagates database errors.
pub async fn team_of(pool: &PgPool, jam_id: Uuid, user_id: Uuid) -> WebResult<Option<Uuid>> {
    Ok(sqlx::query_scalar("SELECT team_id FROM jam_team_members WHERE jam_id = $1 AND user_id = $2")
        .bind(jam_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?)
}

/// Register a team, with its creator as first member.
///
/// # Errors
/// `Validation` when teams are closed, the name is taken or the member is
/// already in a team.
pub async fn create_team(pool: &PgPool, jam_id: Uuid, name: &str, user_id: Uuid) -> WebResult<Uuid> {
    require_member(pool, user_id).await?;
    let jam = find(pool, jam_id).await?;
    if !jam.phase(Utc::now()).teams_open() {
        return invalid("les inscriptions sont closes pour cette jam");
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return invalid("donne un nom à ton équipe (60 caractères maximum)");
    }
    if team_of(pool, jam_id, user_id).await?.is_some() {
        return invalid("tu es déjà dans une équipe pour cette jam");
    }
    let mut tx = pool.begin().await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO jam_teams (jam_id, name, created_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(jam_id)
    .bind(name)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = id else {
        return invalid("une équipe porte déjà ce nom dans cette jam");
    };
    sqlx::query("INSERT INTO jam_team_members (team_id, jam_id, user_id) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(jam_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

/// Register somebody else, at their request: the Bureau gives them a team
/// of their own, named after them unless a name is given. Returns their
/// username and the team's name.
///
/// # Errors
/// `Validation` when teams are closed, the name is taken or the person is
/// already in a team or not a member.
pub async fn enrol(pool: &PgPool, jam_id: Uuid, target: Uuid, name: &str, by: Uuid) -> WebResult<(String, String)> {
    let username: Option<String> = sqlx::query_scalar("SELECT discord_username FROM users WHERE id = $1")
        .bind(target)
        .fetch_one(pool)
        .await?;
    let username = username.unwrap_or_default();
    if team_of(pool, jam_id, target).await?.is_some() {
        return invalid("cette personne est déjà inscrite à cette jam");
    }
    let name = Some(name.trim()).filter(|n| !n.is_empty()).unwrap_or(&username).to_string();
    let team = create_team(pool, jam_id, &name, target).await?;
    let mut tx = pool.begin().await?;
    audit::record_in_tx(&mut tx, Some(by), "jam.member_enrolled", Some("jam_team"), Some(team), serde_json::json!({ "member": username, "team": name })).await?;
    tx.commit().await?;
    Ok((username, name))
}

/// Add a member to one's team.
///
/// # Errors
/// `Validation` when teams are closed, the team is full, the person is not
/// a member or is already in a team; `Forbidden` when the caller is not in
/// the team.
pub async fn add_member(pool: &PgPool, jam_id: Uuid, by: Uuid, username: &str) -> WebResult<()> {
    let jam = find(pool, jam_id).await?;
    if !jam.phase(Utc::now()).teams_open() {
        return invalid("les inscriptions sont closes pour cette jam");
    }
    let Some(team) = team_of(pool, jam_id, by).await? else {
        return invalid("crée d'abord ton équipe");
    };
    let Some(target) = crate::db::queries::users::find_by_reference(pool, username).await? else {
        return invalid("personne n'a ce pseudo sur la plateforme");
    };
    if !crate::db::queries::users::is_member(pool, target).await? {
        return invalid("cette personne n'est pas membre de l'association");
    }
    let size: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jam_team_members WHERE team_id = $1")
        .bind(team)
        .fetch_one(pool)
        .await?;
    if size >= i64::from(jam.max_team_size) {
        return invalid("ton équipe est complète");
    }
    let added = sqlx::query(
        "INSERT INTO jam_team_members (team_id, jam_id, user_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(team)
    .bind(jam_id)
    .bind(target)
    .execute(pool)
    .await?;
    if added.rows_affected() == 0 {
        return invalid("cette personne est déjà dans une équipe pour cette jam");
    }
    Ok(())
}

/// Leave one's team. The last one out removes the team and its game;
/// returns the stored file to remove, if any.
///
/// # Errors
/// `Validation` once teams are closed or when not in a team.
pub async fn leave(pool: &PgPool, jam_id: Uuid, user_id: Uuid) -> WebResult<Option<String>> {
    let jam = find(pool, jam_id).await?;
    if !jam.phase(Utc::now()).teams_open() {
        return invalid("les équipes sont figées : la jam est terminée");
    }
    let Some(team) = team_of(pool, jam_id, user_id).await? else {
        return invalid("tu n'es dans aucune équipe pour cette jam");
    };
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM jam_team_members WHERE team_id = $1 AND user_id = $2")
        .bind(team)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jam_team_members WHERE team_id = $1")
        .bind(team)
        .fetch_one(&mut *tx)
        .await?;
    let mut file = None;
    if left == 0 {
        file = sqlx::query_scalar("SELECT storage_name FROM jam_entries WHERE team_id = $1")
            .bind(team)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
        sqlx::query("DELETE FROM jam_teams WHERE id = $1").bind(team).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(file)
}

/// A game about to be handed in.
#[derive(Debug, Clone, Default)]
pub struct NewEntry {
    /// Title.
    pub title: String,
    /// What it is.
    pub description: Option<String>,
    /// A link to play or download it.
    pub url: Option<String>,
    /// The uploaded file: original name, size, SHA-256, stored name.
    pub file: Option<(String, i64, String, String)>,
}

/// Check that a member can hand in a game now. Returns their team.
///
/// # Errors
/// `Validation` outside the jam or without a team.
pub async fn may_submit(pool: &PgPool, jam_id: Uuid, by: Uuid) -> WebResult<Uuid> {
    let jam = find(pool, jam_id).await?;
    if !jam.phase(Utc::now()).submissions_open() {
        return invalid("les rendus sont ouverts seulement pendant la jam");
    }
    match team_of(pool, jam_id, by).await? {
        Some(team) => Ok(team),
        None => invalid("rejoins ou crée une équipe pour rendre un jeu"),
    }
}

/// Hand in (or replace) the team's game. Returns the stored file it
/// replaced, if any.
///
/// # Errors
/// `Validation` outside the jam, without a title, or with neither a link
/// nor a file; when the caller is in no team.
pub async fn submit(pool: &PgPool, jam_id: Uuid, by: Uuid, new: &NewEntry) -> WebResult<Option<String>> {
    let team = may_submit(pool, jam_id, by).await?;
    let title = new.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return invalid("donne un titre à ton jeu (120 caractères maximum)");
    }
    let url = new.url.as_deref().map(str::trim).filter(|u| !u.is_empty());
    if url.is_some_and(|u| !(u.starts_with("https://") || u.starts_with("http://"))) {
        return invalid("le lien doit commencer par https://");
    }
    let previous: Option<Option<String>> = sqlx::query_scalar("SELECT storage_name FROM jam_entries WHERE team_id = $1")
        .bind(team)
        .fetch_optional(pool)
        .await?;
    // A new file replaces the old one; without one, the old file stays.
    let keep_file = new.file.is_none();
    if url.is_none() && new.file.is_none() && previous.clone().flatten().is_none() {
        return invalid("ajoute un lien vers ton jeu ou son fichier");
    }
    let (filename, size, checksum, stored) = match &new.file {
        Some((f, s, c, st)) => (Some(f.as_str()), Some(*s), Some(c.as_str()), Some(st.as_str())),
        None => (None, None, None, None),
    };
    let description = new.description.as_deref().map(str::trim).filter(|d| !d.is_empty());
    if previous.is_some() {
        // A replacement. Without a new file the old one stays; checking the
        // "link or file" rule on an insert-then-update would refuse that.
        sqlx::query(
            r#"
            UPDATE jam_entries SET
                title = $2, description = $3, url = $4,
                filename     = CASE WHEN $9 THEN filename     ELSE $5 END,
                size_bytes   = CASE WHEN $9 THEN size_bytes   ELSE $6 END,
                checksum     = CASE WHEN $9 THEN checksum     ELSE $7 END,
                storage_name = CASE WHEN $9 THEN storage_name ELSE $8 END,
                submitted_at = NOW()
             WHERE team_id = $1
            "#,
        )
        .bind(team)
        .bind(title)
        .bind(description)
        .bind(url)
        .bind(filename)
        .bind(size)
        .bind(checksum)
        .bind(stored)
        .bind(keep_file)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            r#"
            INSERT INTO jam_entries (team_id, jam_id, title, description, url, filename, size_bytes, checksum, storage_name)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(team)
        .bind(jam_id)
        .bind(title)
        .bind(description)
        .bind(url)
        .bind(filename)
        .bind(size)
        .bind(checksum)
        .bind(stored)
        .execute(pool)
        .await?;
    }
    Ok(if keep_file { None } else { previous.flatten() })
}

/// The stored file of a team's game, with its name and size.
///
/// # Errors
/// `NotFound` when the team handed in no file.
pub async fn entry_file(pool: &PgPool, team_id: Uuid) -> WebResult<(String, String, i64)> {
    let row: Option<(Option<String>, Option<String>, Option<i64>)> =
        sqlx::query_as("SELECT storage_name, filename, size_bytes FROM jam_entries WHERE team_id = $1")
            .bind(team_id)
            .fetch_optional(pool)
            .await?;
    match row {
        Some((Some(stored), Some(name), Some(size))) => Ok((stored, name, size)),
        _ => Err(WebError::NotFound),
    }
}

/// The slides a jam is presented with.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Support {
    /// Original name.
    pub filename: String,
    /// Size.
    pub size_bytes: i64,
    /// SHA-256.
    pub checksum: String,
    /// Name it is stored under.
    pub storage_name: String,
}

/// Whether a file can be a jam's support: slides or a PDF.
#[must_use]
pub fn is_support_file(filename: &str) -> bool {
    std::path::Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["pptx", "ppt", "odp", "pdf"].iter().any(|ok| e.eq_ignore_ascii_case(ok)))
}

/// A jam's support, if the Bureau added one.
///
/// # Errors
/// Propagates database errors.
pub async fn support(pool: &PgPool, jam_id: Uuid) -> WebResult<Option<Support>> {
    Ok(sqlx::query_as::<_, Support>(
        "SELECT filename, size_bytes, checksum, storage_name FROM jam_supports WHERE jam_id = $1",
    )
    .bind(jam_id)
    .fetch_optional(pool)
    .await?)
}

/// Add or replace a jam's support. Returns the stored file it replaced.
///
/// # Errors
/// `NotFound` for an unknown jam; `Validation` for another kind of file.
pub async fn set_support(pool: &PgPool, jam_id: Uuid, by: Uuid, new: &Support) -> WebResult<Option<String>> {
    if !is_support_file(&new.filename) {
        return invalid("le support doit être un fichier PowerPoint, ODP ou PDF");
    }
    find(pool, jam_id).await?;
    let mut tx = pool.begin().await?;
    // Locks the jam, so two uploads at once cannot both miss the file they replace.
    sqlx::query("SELECT 1 FROM game_jams WHERE id = $1 FOR UPDATE").bind(jam_id).execute(&mut *tx).await?;
    let previous: Option<String> = sqlx::query_scalar("SELECT storage_name FROM jam_supports WHERE jam_id = $1")
        .bind(jam_id)
        .fetch_optional(&mut *tx)
        .await?;
    sqlx::query(
        r#"
        INSERT INTO jam_supports (jam_id, filename, size_bytes, checksum, storage_name, added_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (jam_id) DO UPDATE SET
            filename = EXCLUDED.filename, size_bytes = EXCLUDED.size_bytes, checksum = EXCLUDED.checksum,
            storage_name = EXCLUDED.storage_name, added_by = EXCLUDED.added_by, added_at = NOW()
        "#,
    )
    .bind(jam_id)
    .bind(&new.filename)
    .bind(new.size_bytes)
    .bind(&new.checksum)
    .bind(&new.storage_name)
    .bind(by)
    .execute(&mut *tx)
    .await?;
    audit::record_in_tx(&mut tx, Some(by), "jam.support_set", Some("game_jam"), Some(jam_id), serde_json::json!({ "file": new.filename })).await?;
    tx.commit().await?;
    Ok(previous)
}

/// Remove a jam's support. Returns the stored file to delete.
///
/// # Errors
/// `NotFound` when the jam has none.
pub async fn remove_support(pool: &PgPool, jam_id: Uuid, by: Uuid) -> WebResult<String> {
    let mut tx = pool.begin().await?;
    let stored: String = sqlx::query_scalar("DELETE FROM jam_supports WHERE jam_id = $1 RETURNING storage_name")
        .bind(jam_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(WebError::NotFound)?;
    audit::record_in_tx(&mut tx, Some(by), "jam.support_removed", Some("game_jam"), Some(jam_id), serde_json::json!({})).await?;
    tx.commit().await?;
    Ok(stored)
}

/// Give a game a score in a category.
///
/// # Errors
/// `Validation` outside the vote, for one's own team, a game not handed
/// in or a score outside 1–5.
pub async fn vote(
    pool: &PgPool,
    jam_id: Uuid,
    team_id: Uuid,
    category_id: Uuid,
    voter: Uuid,
    score: u8,
) -> WebResult<()> {
    require_member(pool, voter).await?;
    let jam = find(pool, jam_id).await?;
    if jam.phase(Utc::now()) != Phase::Voting {
        return invalid("le vote n'est pas ouvert");
    }
    if !(1..=5).contains(&score) {
        return invalid("une note va de 1 à 5");
    }
    if team_of(pool, jam_id, voter).await? == Some(team_id) {
        return invalid("tu ne votes pas pour ton propre jeu");
    }
    let kind = scored_kind(pool, jam_id, team_id, category_id).await?;
    if kind == CategoryKind::Overall {
        return invalid("cette catégorie se calcule à partir des autres : on ne la note pas");
    }
    sqlx::query(
        r#"
        INSERT INTO jam_votes (category_id, team_id, voter_id, jam_id, score, jury)
        VALUES ($1, $2, $3, $4, $5, FALSE)
        ON CONFLICT (category_id, team_id, voter_id) DO UPDATE
           SET score = EXCLUDED.score, jury = EXCLUDED.jury, voted_at = NOW()
        "#,
    )
    .bind(category_id)
    .bind(team_id)
    .bind(voter)
    .bind(jam_id)
    .bind(i16::from(score))
    .execute(pool)
    .await?;
    Ok(())
}

/// A voter's own scores: (team, category) → score.
///
/// # Errors
/// Propagates database errors.
pub async fn my_votes(pool: &PgPool, jam_id: Uuid, voter: Uuid) -> WebResult<HashMap<(Uuid, Uuid), u8>> {
    let rows: Vec<(Uuid, Uuid, i16)> = sqlx::query_as(
        "SELECT team_id, category_id, score FROM jam_votes WHERE jam_id = $1 AND voter_id = $2",
    )
    .bind(jam_id)
    .bind(voter)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(t, c, s)| ((t, c), u8::try_from(s).unwrap_or(0)))
        .collect())
}

/// How a category is decided, once sure it and the game are in this jam.
async fn scored_kind(pool: &PgPool, jam_id: Uuid, team_id: Uuid, category_id: Uuid) -> WebResult<CategoryKind> {
    let kind: Option<String> = sqlx::query_scalar(
        "SELECT kind FROM jam_categories WHERE id = $2 AND jam_id = $3 \
            AND EXISTS (SELECT 1 FROM jam_entries WHERE team_id = $1 AND jam_id = $3)",
    )
    .bind(team_id)
    .bind(category_id)
    .bind(jam_id)
    .fetch_optional(pool)
    .await?;
    match kind {
        Some(k) => Ok(CategoryKind::parse(&k)),
        None => invalid("ce jeu ou cette catégorie n'existe pas dans cette jam"),
    }
}

/// Somebody on a jam's special jury.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Juror {
    /// Row id.
    pub id: Uuid,
    /// The jam.
    pub jam_id: Uuid,
    /// Name the Bureau gave.
    pub name: String,
    /// Their private link's key.
    pub token: String,
    /// When they confirmed.
    pub accepted_at: Option<DateTime<Utc>>,
    /// Scores given.
    pub scores: i64,
}

const SELECT_JUROR: &str = "SELECT r.id, r.jam_id, r.name, r.token, r.accepted_at, \
    (SELECT COUNT(*) FROM jam_jury_votes v WHERE v.juror_id = r.id) AS scores FROM jam_jurors r";

/// A jam's jurors, in the order they were invited.
///
/// # Errors
/// Propagates database errors.
pub async fn jurors(pool: &PgPool, jam_id: Uuid) -> WebResult<Vec<Juror>> {
    Ok(sqlx::query_as::<_, Juror>(&format!("{SELECT_JUROR} WHERE r.jam_id = $1 ORDER BY r.invited_at"))
        .bind(jam_id)
        .fetch_all(pool)
        .await?)
}

/// The juror a private link belongs to.
///
/// # Errors
/// `NotFound` for an unknown link.
pub async fn juror_by_token(pool: &PgPool, token: &str) -> WebResult<Juror> {
    sqlx::query_as::<_, Juror>(&format!("{SELECT_JUROR} WHERE r.token = $1"))
        .bind(token)
        .fetch_optional(pool)
        .await?
        .ok_or(WebError::NotFound)
}

/// Invite somebody on the special jury.
///
/// # Errors
/// `Validation` without a name or once the results are out.
pub async fn invite_juror(pool: &PgPool, jam_id: Uuid, name: &str, by: Uuid) -> WebResult<()> {
    let jam = find(pool, jam_id).await?;
    if matches!(jam.phase(Utc::now()), Phase::Deliberation | Phase::Results) {
        return invalid("le vote est clos : le jury ne change plus");
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return invalid("donne le nom de la personne (80 caractères maximum)");
    }
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO jam_jurors (jam_id, name, token, invited_by) VALUES ($1, $2, $3, $4)")
        .bind(jam_id)
        .bind(name)
        .bind(crate::services::tokens::generate())
        .bind(by)
        .execute(&mut *tx)
        .await?;
    audit::record_in_tx(&mut tx, Some(by), "jam.juror_invited", Some("game_jam"), Some(jam_id), serde_json::json!({ "name": name })).await?;
    tx.commit().await?;
    Ok(())
}

/// Take somebody off the special jury, with their scores: the link stops working.
///
/// # Errors
/// `NotFound` for an unknown juror; `Validation` once the vote is closed.
pub async fn remove_juror(pool: &PgPool, id: Uuid, by: Uuid) -> WebResult<()> {
    let found: Option<(Uuid, String)> = sqlx::query_as("SELECT jam_id, name FROM jam_jurors WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let Some((jam_id, name)) = found else { return Err(WebError::NotFound) };
    let jam = find(pool, jam_id).await?;
    if matches!(jam.phase(Utc::now()), Phase::Deliberation | Phase::Results) {
        return invalid("le vote est clos : le jury ne change plus");
    }
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM jam_jurors WHERE id = $1").bind(id).execute(&mut *tx).await?;
    audit::record_in_tx(&mut tx, Some(by), "jam.juror_removed", Some("game_jam"), Some(jam_id), serde_json::json!({ "name": name })).await?;
    tx.commit().await?;
    Ok(())
}

/// A juror confirms. Doing it twice changes nothing.
///
/// # Errors
/// `NotFound` for an unknown link.
pub async fn accept_jury(pool: &PgPool, token: &str) -> WebResult<()> {
    let done = sqlx::query("UPDATE jam_jurors SET accepted_at = COALESCE(accepted_at, NOW()) WHERE token = $1")
        .bind(token)
        .execute(pool)
        .await?;
    if done.rows_affected() == 0 {
        return Err(WebError::NotFound);
    }
    Ok(())
}

/// A juror scores a game in a category.
///
/// # Errors
/// `Validation` outside the vote, before confirming, in a category the jury
/// does not score, or for a score outside 1–5.
pub async fn jury_vote(pool: &PgPool, token: &str, team_id: Uuid, category_id: Uuid, score: u8) -> WebResult<()> {
    let juror = juror_by_token(pool, token).await?;
    if juror.accepted_at.is_none() {
        return invalid("confirme d'abord ta place dans le jury");
    }
    if find(pool, juror.jam_id).await?.phase(Utc::now()) != Phase::Voting {
        return invalid("le vote n'est pas ouvert");
    }
    if !(1..=5).contains(&score) {
        return invalid("une note va de 1 à 5");
    }
    if scored_kind(pool, juror.jam_id, team_id, category_id).await? != CategoryKind::Judged {
        return invalid("le jury ne note pas cette catégorie");
    }
    sqlx::query(
        "INSERT INTO jam_jury_votes (category_id, team_id, juror_id, jam_id, score) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (category_id, team_id, juror_id) DO UPDATE SET score = EXCLUDED.score, voted_at = NOW()",
    )
    .bind(category_id)
    .bind(team_id)
    .bind(juror.id)
    .bind(juror.jam_id)
    .bind(i16::from(score))
    .execute(pool)
    .await?;
    Ok(())
}

/// A juror's own scores, by (team, category).
///
/// # Errors
/// Propagates database errors.
pub async fn jury_scores(pool: &PgPool, juror: Uuid) -> WebResult<Vec<(Uuid, Uuid, i16)>> {
    Ok(sqlx::query_as("SELECT team_id, category_id, score FROM jam_jury_votes WHERE juror_id = $1")
        .bind(juror)
        .fetch_all(pool)
        .await?)
}

/// Where every game stands in every category, best first.
///
/// # Errors
/// Propagates database errors.
pub async fn standings(
    pool: &PgPool,
    jam: &Jam,
    cats: &[Category],
    teams: &[Team],
) -> WebResult<HashMap<Uuid, Vec<Standing<Uuid>>>> {
    let jam_id = jam.id;
    let all = votes(pool, jam_id).await?;
    let penalty = u8::try_from(jam.late_penalty.clamp(0, 100)).unwrap_or(0);
    let late = |t: &Team, s: Standing<Uuid>| if jam.late_team(t) { s.penalised(penalty) } else { s };
    let of = |cat: Uuid, team: Uuid| standing(team, all.get(&(cat, team)).map_or(&[][..], Vec::as_slice));
    let judged: Vec<&Category> = cats.iter().filter(|c| c.kind() == CategoryKind::Judged).collect();
    Ok(cats
        .iter()
        .map(|c| {
            let rows = teams
                .iter()
                .filter(|t| t.entry.is_some())
                .map(|t| {
                    if c.kind() != CategoryKind::Overall {
                        return late(t, of(c.id, t.id));
                    }
                    let parts: Vec<_> = judged
                        .iter()
                        .map(|j| {
                            let s = of(j.id, t.id);
                            Part { jury: s.jury, members: s.members, weight: u16::try_from(j.weight).unwrap_or(0), votes: s.votes }
                        })
                        .collect();
                    late(t, overall(t.id, &parts))
                })
                .collect();
            (c.id, order(rows))
        })
        .collect())
}

/// Every vote of a jam that counts, by (category, team): the special jury's
/// and the members'. Members' are left out from somebody
/// who rated fewer than [`MIN_RATED_GAMES`] games, unless they rated every
/// game they could.
///
/// # Errors
/// Propagates database errors.
pub async fn votes(pool: &PgPool, jam_id: Uuid) -> WebResult<HashMap<(Uuid, Uuid), Vec<Vote>>> {
    let rows: Vec<(Uuid, Uuid, bool, i16)> =
        sqlx::query_as(
            r#"
            SELECT v.category_id, v.team_id, FALSE AS jury, v.score
              FROM jam_votes v
              JOIN (SELECT voter_id, COUNT(DISTINCT team_id) AS games
                      FROM jam_votes WHERE jam_id = $1 GROUP BY voter_id) r USING (voter_id)
             WHERE v.jam_id = $1
               AND r.games >= LEAST($2, (
                   SELECT COUNT(*) FROM jam_entries e
                    WHERE e.jam_id = $1
                      AND NOT EXISTS (SELECT 1 FROM jam_team_members m
                                       WHERE m.team_id = e.team_id AND m.user_id = v.voter_id)))
            UNION ALL
            SELECT category_id, team_id, TRUE, score FROM jam_jury_votes WHERE jam_id = $1
            "#,
        )
        .bind(jam_id)
        .bind(i64::try_from(MIN_RATED_GAMES).unwrap_or(i64::MAX))
        .fetch_all(pool)
        .await?;
    let mut out: HashMap<(Uuid, Uuid), Vec<Vote>> = HashMap::new();
    for (c, t, jury, score) in rows {
        out.entry((c, t)).or_default().push(Vote { jury, score: u8::try_from(score).unwrap_or(0) });
    }
    Ok(out)
}

/// The winners, by category: (team, score).
///
/// # Errors
/// Propagates database errors.
pub async fn awards(pool: &PgPool, jam_id: Uuid) -> WebResult<HashMap<Uuid, (Uuid, f32)>> {
    let rows: Vec<(Uuid, Uuid, f32)> =
        sqlx::query_as("SELECT category_id, team_id, score FROM jam_awards WHERE jam_id = $1")
            .bind(jam_id)
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().map(|(c, t, s)| (c, (t, s))).collect())
}

/// Publish the results: decide each category, pay XP and badges, announce.
/// Done once, after the vote closes, in one transaction.
///
/// # Errors
/// `Validation` before the vote closes or when already published.
pub async fn publish(pool: &PgPool, channels: DiscordChannels, jam_id: Uuid, by: Uuid) -> WebResult<()> {
    let jam = find(pool, jam_id).await?;
    match jam.phase(Utc::now()) {
        Phase::Deliberation => {}
        Phase::Results => return invalid("les résultats sont déjà publiés"),
        _ => return invalid("les résultats se publient une fois le vote clos"),
    }
    let cats = categories(pool, jam_id).await?;
    let teams = teams(pool, jam_id).await?;
    let entrants: Vec<&Team> = teams.iter().filter(|t| t.entry.is_some()).collect();
    let standings = standings(pool, &jam, &cats, &teams).await?;
    let label = format!("Game jam : {}", jam.title);

    let mut tx = pool.begin().await?;
    let published = sqlx::query(
        "UPDATE game_jams SET results_published_at = NOW() WHERE id = $1 AND results_published_at IS NULL",
    )
    .bind(jam_id)
    .execute(&mut *tx)
    .await?;
    if published.rows_affected() == 0 {
        return invalid("les résultats sont déjà publiés");
    }

    // Everybody who handed in a game: participation XP and the Jammeur badge.
    for team in &entrants {
        for member in &team.member_ids {
            let earned = if jam.late_team(team) { jam.late_xp.unwrap_or(jam.participation_xp) } else { jam.participation_xp };
            if earned > 0 {
                let mut grant = xp::XpGrant::new(*member, earned, XpSource::Project);
                grant.description = Some(&label);
                grant.apply_multipliers = false;
                xp::grant_in_tx(&mut tx, channels, &grant).await?;
            }
            award_badge(&mut tx, *member, SpecialBadge::GameJamParticipant, by).await?;
        }
    }

    // Each category: its winner, their XP and the winner's badge.
    let mut lines = Vec::new();
    for cat in &cats {
        let first = standings.get(&cat.id).and_then(|s| s.first());
        let Some((first, score)) = first.and_then(|s| s.score.map(|score| (s, score))) else {
            lines.push(format!("**{}** : aucun vote", cat.name));
            continue;
        };
        let winning = first.entry;
        #[allow(clippy::cast_possible_truncation)]
        let score32 = score as f32;
        sqlx::query("INSERT INTO jam_awards (category_id, jam_id, team_id, score) VALUES ($1, $2, $3, $4)")
            .bind(cat.id)
            .bind(jam_id)
            .bind(winning)
            .bind(score32)
            .execute(&mut *tx)
            .await?;
        let team = entrants.iter().find(|t| t.id == winning);
        if let Some(team) = team {
            for member in &team.member_ids {
                if cat.xp_reward > 0 {
                    let why = format!("{label}, {}", cat.name);
                    let mut grant = xp::XpGrant::new(*member, cat.xp_reward, XpSource::Project);
                    grant.description = Some(&why);
                    grant.apply_multipliers = false;
                    xp::grant_in_tx(&mut tx, channels, &grant).await?;
                }
                award_badge(&mut tx, *member, SpecialBadge::GameJamWinner, by).await?;
                if crowns_champion(&cat.name, cat.reward.as_deref()) {
                    award_badge(&mut tx, *member, SpecialBadge::GameJamChampion, by).await?;
                }
            }
            let reward = cat.reward.as_deref().map(|r| format!(" ({r})")).unwrap_or_default();
            lines.push(format!("**{}**{reward} : {} ({}), {}", cat.name, team.name, team.members.join(", "), score_line(first)));
        }
    }

    audit::record_in_tx(&mut tx, Some(by), "jam.results_published", Some("game_jam"), Some(jam_id), serde_json::json!({ "title": jam.title })).await?;
    notifications::enqueue(
        &mut tx,
        channels,
        &Announcement::jam(
            "🏆 Résultats de la game jam",
            format!("**{}**\n{}\nBravo à toutes les équipes qui ont rendu un jeu !", jam.title, lines.join("\n")),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// "4,20 / 5 (jury 4,50, votes 3,90)".
#[must_use]
pub fn score_line<T>(s: &Standing<T>) -> String {
    let fr = |x: f64| format!("{x:.2}").replace('.', ",");
    let total = s.score.map_or_else(|| "pas de note".to_string(), |x| format!("{} / 5", fr(x)));
    let late = if s.penalty > 0 { format!(", rendu en retard −{} %", s.penalty) } else { String::new() };
    match (s.jury, s.members) {
        (Some(j), Some(m)) => format!("{total} (jury {}, votes {}{late})", fr(j), fr(m)),
        (Some(_), None) => format!("{total} (jury seul{late})"),
        (None, Some(_)) => format!("{total} (votes seuls{late})"),
        (None, None) if s.penalty > 0 => format!("{total} (rendu en retard)"),
        (None, None) => total,
    }
}

async fn award_badge(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    badge: SpecialBadge,
    by: Uuid,
) -> WebResult<()> {
    sqlx::query(
        "INSERT INTO special_badges (user_id, badge_type, awarded_by) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, badge_type) DO NOTHING",
    )
    .bind(user_id)
    .bind(badge.as_str())
    .bind(by)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn jam(now: DateTime<Utc>) -> NewJam {
        NewJam {
            title: "Jam d'hiver".into(),
            description: None,
            rules: None,
            theme: "Lumière".into(),
            starts_at: now + Duration::days(1),
            ends_at: now + Duration::days(3),
            voting_ends_at: now + Duration::days(5),
            max_team_size: 4,
            participation_xp: 100,
            categories: vec![("Gameplay".into(), Some("Goodies".into()), 300, 1)],
        }
    }

    #[test]
    fn a_well_formed_jam_passes() {
        let now = Utc::now();
        assert!(validate(&jam(now), now).is_ok());
    }

    #[test]
    fn dates_must_follow_each_other() {
        let now = Utc::now();
        let mut j = jam(now);
        j.ends_at = j.starts_at;
        assert!(validate(&j, now).is_err());
        let mut j = jam(now);
        j.voting_ends_at = j.ends_at;
        assert!(validate(&j, now).is_err());
        let mut j = jam(now);
        j.starts_at = now - Duration::hours(1);
        assert!(validate(&j, now).is_err());
    }

    #[test]
    fn categories_are_required_and_distinct() {
        let now = Utc::now();
        let mut j = jam(now);
        j.categories.clear();
        assert!(validate(&j, now).is_err());
        let mut j = jam(now);
        j.categories.push(("GAMEplay".into(), None, 100, 1));
        assert!(validate(&j, now).is_err());
    }

    #[test]
    fn the_best_game_needs_categories_to_come_from() {
        let now = Utc::now();
        let mut j = jam(now);
        j.categories = vec![("Meilleur jeu".into(), None, 300, 1)];
        assert!(validate(&j, now).is_err());
    }

    #[test]
    fn both_results_are_told() {
        let s = Standing { entry: (), jury: Some(4.5), members: Some(3.9), score: Some(4.2), votes: 4, penalty: 0 };
        assert_eq!(score_line(&s), "4,20 / 5 (jury 4,50, votes 3,90)");
        assert_eq!(score_line(&s.penalised(10)), "3,78 / 5 (jury 4,50, votes 3,90, rendu en retard −10 %)");
    }

    #[test]
    fn a_support_is_slides_or_a_pdf() {
        assert!(is_support_file("Winter Jam.pptx"));
        assert!(is_support_file("JAM.PDF"));
        assert!(!is_support_file("jeu.exe"));
        assert!(!is_support_file("pptx"));
    }

    #[test]
    fn times_show_as_typed() {
        let at = DateTime::parse_from_rfc3339("2026-12-01T09:00:00Z").unwrap().with_timezone(&Utc);
        assert_eq!(local_stamp(at), "01/12/2026 à 10:00");
    }
}
