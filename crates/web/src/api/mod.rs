//! View models shared by the server and the browser.
//!
//! Everything here compiles for **both** targets: the Axum handlers and
//! Leptos server functions produce these types, and the hydrated WASM
//! bundle consumes them. That is the whole reason the frontend is Rust —
//! a rank threshold or a track colour is defined once and used on both
//! sides of the wire.
//!
//! These are deliberately *flat and owned*: no `chrono` types, no
//! borrowed data, nothing that fails to round-trip through the
//! SSR/hydration boundary. Timestamps cross as pre-formatted strings,
//! because the browser only ever displays them.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// API error.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
#[error("{message}")]
pub struct ApiError {
    /// Machine-readable error code (matches `WebError::code()`).
    pub code: String,
    /// Human-readable message.
    pub message: String,
}

/// Error response envelope, mirroring the server's JSON shape.
#[derive(Debug, Deserialize)]
pub struct ErrorEnvelope {
    /// The error itself.
    pub error: ApiError,
}

// ---------------------------------------------------------------------------
// Profile
// ---------------------------------------------------------------------------

/// The signed-in member, as every page needs them.
///
/// `PartialEq` but not `Eq`: `streak_multiplier` is an `f64`, and
/// Leptos only needs structural comparison to decide whether to re-render.
///
/// The several `bool` fields are independent facts the UI branches on
/// (verified? onboarded? may see the admin link?), so
/// `struct_excessive_bools` is not useful advice here.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MeView {
    /// Name to display.
    pub display_name: String,
    /// Avatar URL.
    pub avatar_url: Option<String>,
    /// Total XP.
    pub xp_total: i64,
    /// Title of the next rank earned by XP; `None` at the top.
    pub next_rank_title: Option<String>,
    /// XP earned since the current rank began.
    pub rank_xp_into: i64,
    /// XP between the current rank and the next.
    pub rank_xp_needed: i64,
    /// Rank identifier.
    pub global_rank: String,
    /// Rank display title.
    pub rank_title: String,
    /// Rank accent colour.
    pub rank_color: String,
    /// Bureau role identifier, if any.
    pub bureau_role: Option<String>,
    /// Principal office's display title, if any.
    pub bureau_title: Option<String>,
    /// Every office held, display titles in protocol order. A member may
    /// hold several; the profile shows them all.
    pub office_titles: Vec<String>,
    /// Consecutive active days.
    pub streak_days: i32,
    /// Multiplier the current streak is worth, e.g. `1.25`.
    pub streak_multiplier: f64,
    /// Whether this account belongs to the association — on the Discord
    /// server, holding an office, or admitted by the Bureau. This is
    /// what opens the association's own pages.
    pub is_member: bool,
    /// Linked GitHub login.
    pub github_username: Option<String>,
    /// Place on the all-time board.
    pub leaderboard_position: Option<i64>,
    /// Whether onboarding (track selection) is still outstanding.
    pub needs_onboarding: bool,
    /// Whether this member can reach the admin panel.
    pub can_access_admin: bool,
    /// Whether this member may appoint people — President or
    /// Vice-President only.
    pub can_appoint: bool,
    /// Whether this member can mint QR codes.
    pub can_generate_qr: bool,
    /// Whether this member holds `Reviewer` or above in any track, and
    /// therefore has a review queue worth showing.
    pub can_review: bool,
    /// Whether the entrance tests page is for them: a Bureau office
    /// holder, or somebody who is not a verified member yet.
    pub can_see_tests: bool,
    /// Not on the Discord server and not admitted: signing up waits for
    /// an entrance test.
    pub is_candidate: bool,
}

// ---------------------------------------------------------------------------
// Tracks and badges
// ---------------------------------------------------------------------------

/// A member's standing in one track.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackView {
    /// Canonical identifier.
    pub id: String,
    /// Emoji shown beside the name.
    pub emoji: String,
    /// Theme colour.
    pub color: String,
    /// Chosen specialization.
    pub specialization: Option<String>,
    /// Role held inside the track.
    pub role: String,
    /// XP accumulated in this track.
    pub xp: i64,
}

/// One of the 8 tracks, with its specializations — the onboarding picker.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackOption {
    /// Canonical identifier.
    pub id: String,
    /// Emoji.
    pub emoji: String,
    /// Theme colour.
    pub color: String,
    /// Canonical specializations for this track.
    pub specializations: Vec<String>,
    /// Whether the member already belongs to it.
    pub joined: bool,
}

/// A badge, held or merely on offer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BadgeItem {
    /// Canonical identifier.
    pub id: String,
    /// Display label.
    pub title: String,
    /// How it is earned.
    pub description: String,
    /// Whether the member holds it.
    pub held: bool,
}

// ---------------------------------------------------------------------------
// Leaderboard
// ---------------------------------------------------------------------------

/// One row of a leaderboard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeaderboardEntry {
    /// 1-based position.
    pub position: usize,
    /// Name to display.
    pub display_name: String,
    /// Avatar.
    pub avatar_url: Option<String>,
    /// XP within the scope shown.
    pub xp: i64,
    /// Rank (or track role, on a track board).
    pub rank: String,
    /// The title to show for `rank`: the member title, or the track title
    /// on a track board.
    pub rank_title: String,
    /// Accent colour for the row: the rank's ring, or the track's colour.
    pub rank_color: String,
    /// Level.
    pub level: i32,
    /// Streak.
    pub streak_days: i32,
    /// Whether this row is the viewer.
    pub is_me: bool,
}

/// A leaderboard plus what it is scoped to.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeaderboardView {
    /// `all`, `season` or `track`.
    pub scope: String,
    /// Season or track name, when relevant.
    pub label: Option<String>,
    /// The rows.
    pub entries: Vec<LeaderboardEntry>,
    /// The viewer is not a registered member, so no rows were sent.
    pub restricted: bool,
}

// ---------------------------------------------------------------------------
// Quests
// ---------------------------------------------------------------------------

/// A quest with the viewer's progress folded in.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QuestItem {
    /// Quest id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Description.
    pub description: Option<String>,
    /// XP paid on completion.
    pub xp_reward: i32,
    /// `Weekly`, `Special` or `Hidden`.
    pub quest_type: String,
    /// What is counted, in words.
    pub condition_label: String,
    /// Progress so far.
    pub progress: i32,
    /// Target.
    pub target: i32,
    /// Track restriction, if any.
    pub track: Option<String>,
    /// Whether the viewer has finished it.
    pub completed: bool,
    /// Human-readable time remaining, e.g. "3 j restants".
    pub time_left: String,
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

/// A project card.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectCard {
    /// Project id.
    pub id: String,
    /// Name.
    pub name: String,
    /// One-liner.
    pub short_description: Option<String>,
    /// Primary track.
    pub track: String,
    /// Track emoji.
    pub track_emoji: String,
    /// Lifecycle status.
    pub status: String,
    /// Rarity tier.
    pub rarity: String,
    /// Rarity colour.
    pub rarity_color: String,
    /// Card image.
    pub thumbnail_url: Option<String>,
    /// Credited contributors.
    pub contributor_count: i64,
    /// Release date, pre-formatted.
    pub released_on: Option<String>,
}

/// One track's verdict on a project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerdictItem {
    /// Track concerned.
    pub track: String,
    /// Verdict.
    pub status: String,
    /// Reviewer.
    pub reviewer_name: Option<String>,
    /// Written feedback.
    pub feedback: Option<String>,
}

/// A credited contributor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContributorItem {
    /// Name.
    pub display_name: String,
    /// Avatar.
    pub avatar_url: Option<String>,
    /// Track they worked in.
    pub track: String,
    /// Role on the project.
    pub role: Option<String>,
}

/// Full project view.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectDetailView {
    /// Card fields.
    pub card: ProjectCard,
    /// Long description.
    pub long_description: Option<String>,
    /// Repository.
    pub github_repo_url: Option<String>,
    /// itch.io page.
    pub itch_url: Option<String>,
    /// Gallery.
    pub screenshots: Vec<String>,
    /// Contributors.
    pub contributors: Vec<ContributorItem>,
    /// Per-track verdicts.
    pub validations: Vec<VerdictItem>,
    /// What the viewer may do here.
    pub rights: ProjectRights,
}

/// A project waiting for the viewer's verdict.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewItem {
    /// Project id.
    pub project_id: String,
    /// Project name.
    pub name: String,
    /// One-liner.
    pub short_description: Option<String>,
    /// The track being asked of the viewer.
    pub track: String,
    /// Who submitted it.
    pub author_name: String,
}

/// What the viewer is allowed to do on a project detail page.
///
/// Computed server-side from `Authority`, because the browser must never
/// be the thing deciding what somebody may do — it only decides what to
/// draw. Every action behind these flags is re-checked by the API.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectRights {
    /// May open a review round on this project.
    pub can_submit: bool,
    /// May publish it.
    pub can_release: bool,
    /// Tracks the viewer may render a verdict for, right now.
    pub reviewable_tracks: Vec<String>,
    /// May attach a build: credited on the project, or leads its track.
    pub can_upload: bool,
}

// ---------------------------------------------------------------------------
// XP history and attendance
// ---------------------------------------------------------------------------

/// One line of a member's XP ledger.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct XpEntry {
    /// Signed amount.
    pub amount: i32,
    /// Source label.
    pub source: String,
    /// Track, when track-scoped.
    pub track: Option<String>,
    /// Ledger line.
    pub description: Option<String>,
    /// Pre-formatted timestamp.
    pub when: String,
}

/// One attendance record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AttendanceEntry {
    /// Event name.
    pub event_name: String,
    /// XP credited.
    pub xp: i32,
    /// Pre-formatted timestamp.
    pub when: String,
}

/// A build attached to a project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileItem {
    /// Row id, used to build the download link.
    pub id: String,
    /// Original filename.
    pub filename: String,
    /// Kind, guessed from the extension.
    pub kind: String,
    /// Human-readable size, e.g. "42,3 Mo".
    pub size: String,
    /// Release tag.
    pub version: String,
    /// What changed.
    pub changelog: Option<String>,
    /// Pre-formatted upload date.
    pub when: String,
}

/// A conversation with Kumo on the platform.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct KumoChatView {
    /// Messages, oldest first.
    pub messages: Vec<ChatMessage>,
}

/// One message of a conversation with Kumo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    /// Kumo's answer, rather than the visitor's message.
    pub from_kumo: bool,
    /// Who answered: "Kumo", or the Bureau member who answered in its
    /// place. Empty for the visitor's own messages.
    pub author: String,
    /// Text.
    pub body: String,
    /// Pre-formatted time written.
    pub when: String,
    /// `kumo` for an answer; for a visitor's message `pending` (not yet
    /// passed on), `relayed` (passed on to Kumo) or `failed`.
    pub status: String,
}

/// The entrance tests page, as the viewer may see it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TestsView {
    /// `bureau`, `candidate` (signed in with Discord, not a member),
    /// `member` (not for them) or `signin`.
    pub access: String,
    /// Sessions the viewer may see: every one for the Bureau, the open
    /// ones for everybody else.
    pub tests: Vec<TestItem>,
    /// Admitted by the Bureau through the former Discord sign-in path.
    pub admitted: bool,
    /// Their invitation to the server, once admitted that way.
    pub invite_url: Option<String>,
}

/// One entrance test session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TestItem {
    /// Row id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Instructions beyond the subject.
    pub description: Option<String>,
    /// Pre-formatted closing time.
    pub closes: String,
    /// "3 j restants", "terminée"…
    pub time_left: String,
    /// Whether work is still accepted.
    pub open: bool,
    /// Size of the PDF subject.
    pub subject_size: String,
    /// Work handed in through the former Discord sign-in (Bureau).
    pub submissions: i64,
    /// Pre-registrations (Bureau).
    pub applications: i64,
    /// Pre-registrations waiting on the Bureau: access or verdict.
    pub waiting: i64,
}

/// Work handed in, as shown next to an application.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandedInWork {
    /// Original filename.
    pub filename: String,
    /// Human-readable size.
    pub size: String,
    /// Pre-formatted time handed in.
    pub when: String,
}

/// An applicant's own page, reached through their private link.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApplicationView {
    /// Session title.
    pub test_title: String,
    /// Session instructions.
    pub test_description: Option<String>,
    /// Pre-formatted closing time.
    pub closes: String,
    /// "3 j restants", "terminée"…
    pub time_left: String,
    /// Whether the session still accepts work.
    pub open: bool,
    /// Size of the PDF subject.
    pub subject_size: String,
    /// `Requested`, `Granted`, `Refused`, `HandedIn`, `Admitted`, `Rejected`.
    pub status: String,
    /// Their full name.
    pub full_name: String,
    /// Their Discord username.
    pub discord: String,
    /// What they handed in, if anything.
    pub work: Option<HandedInWork>,
    /// Their private link, in full, for them to keep.
    pub link: String,
}

/// A pre-registration, as the Bureau handles it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApplicationItem {
    /// Row id, for the decisions and the download link.
    pub id: String,
    /// Full name.
    pub full_name: String,
    /// E-mail.
    pub email: String,
    /// GitHub username.
    pub github: String,
    /// Discord username.
    pub discord: String,
    /// Why they want to join.
    pub motivation: Option<String>,
    /// `Requested`, `Granted`, `Refused`, `HandedIn`, `Admitted`, `Rejected`.
    pub status: String,
    /// Pre-formatted time they pre-registered.
    pub registered: String,
    /// What they handed in, if anything.
    pub work: Option<HandedInWork>,
    /// Their note with the work.
    pub comment: Option<String>,
    /// Their invitation to the server, once admitted.
    pub invite_url: Option<String>,
}

/// A hand-in, as the Bureau reviews it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubmissionItem {
    /// Row id, for the download link and grading.
    pub id: String,
    /// Candidate's display name.
    pub candidate: String,
    /// Their Discord handle.
    pub handle: Option<String>,
    /// Original filename.
    pub filename: String,
    /// Human-readable size.
    pub size: String,
    /// Pre-formatted time handed in.
    pub when: String,
    /// The candidate's note.
    pub comment: Option<String>,
    /// `Admitted`, `Rejected`, or `None` while ungraded.
    pub verdict: Option<String>,
}

/// A member share: a script, some lore, a game or assets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShareItem {
    /// Row id, used to build the download link.
    pub id: String,
    /// Title.
    pub title: String,
    /// What it is about.
    pub description: Option<String>,
    /// `Script`, `Lore`, `Game`, `Asset` or `Other`.
    pub kind: String,
    /// French label for the kind.
    pub kind_label: String,
    /// Whether it is a link rather than a file.
    pub is_link: bool,
    /// Original filename, for a file.
    pub filename: Option<String>,
    /// Human-readable size, for a file.
    pub size: Option<String>,
    /// Site the link points to, for a link.
    pub host: Option<String>,
    /// Downloads so far.
    pub downloads: i64,
    /// Who posted it.
    pub author: String,
    /// Pre-formatted posting date.
    pub when: String,
    /// Whether the viewer may remove it (its author, or moderation).
    pub may_delete: bool,
}

/// The shares page.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SharesView {
    /// Every share, newest first.
    pub items: Vec<ShareItem>,
    /// Whether the viewer is signed in.
    pub signed_in: bool,
    /// Whether the viewer may post and download: signed in with a
    /// verified address.
    pub can_upload: bool,
}

/// A resource-library entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResourceItem {
    /// Entry id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Link.
    pub url: String,
    /// `Tutorial`, `Tool`, `Asset`, `Doc` or `Video`.
    pub kind: Option<String>,
    /// Tracks it is relevant to.
    pub tracks: Vec<String>,
    /// Difficulty band.
    pub level: Option<String>,
    /// Who proposed it.
    pub submitted_by: String,
    /// Whether a validator signed off.
    pub validated: bool,
    /// Vote tally.
    pub votes: i32,
    /// Whether the viewer has voted.
    pub has_voted: bool,
    /// Whether the viewer may validate entries.
    pub may_validate: bool,
}

/// One line of the audit trail, as the Bureau panel shows it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditLine {
    /// Who acted. "la plateforme" when the platform acted on its own.
    pub actor: String,
    /// Dotted action name.
    pub action: String,
    /// Free-form details.
    pub detail: String,
    /// Pre-formatted timestamp.
    pub when: String,
}

// ---------------------------------------------------------------------------
// Character sheet
// ---------------------------------------------------------------------------

/// Everything about a member, for the profile page and the exportable
/// sheet.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SheetView {
    /// The member.
    pub me: MeView,
    /// Their tracks.
    pub tracks: Vec<TrackView>,
    /// Badges held.
    pub badges: Vec<BadgeItem>,
    /// Recent XP.
    pub recent_xp: Vec<XpEntry>,
    /// Recent attendance.
    pub attendance: Vec<AttendanceEntry>,
    /// Projects they are credited on.
    pub projects: Vec<ProjectCard>,
}

// ---------------------------------------------------------------------------
// Small display helpers, shared by SSR and the browser
// ---------------------------------------------------------------------------

/// Format an XP number with a thin space every three digits.
///
/// `12345` becomes `12 345`, which is the French convention the rest of
/// the UI uses.
#[must_use]
pub fn format_xp(xp: i64) -> String {
    let negative = xp < 0;
    let digits = xp.abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);

    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

/// Render a byte count the way a person reads it.
///
/// Builds are megabytes, so the unit matters more than the precision:
/// "42,3 Mo" tells a member whether the download is worth starting on
/// their connection, which `44346573` does not.
#[must_use]
pub fn format_bytes(bytes: i64) -> String {
    const KO: f64 = 1024.0;
    // A file size is bounded by the 500 MB upload cap, far inside the
    // f64 mantissa, and the result is a label rounded to one decimal.
    #[allow(clippy::cast_precision_loss)]
    let b = bytes.max(0) as f64;
    if b < KO {
        return format!("{bytes} o");
    }
    let (value, unit) = if b < KO * KO {
        (b / KO, "Ko")
    } else if b < KO * KO * KO {
        (b / (KO * KO), "Mo")
    } else {
        (b / (KO * KO * KO), "Go")
    };
    format!("{value:.1} {unit}").replace('.', ",")
}

/// Percentage of a level bar that should be filled, clamped to 0-100.
#[must_use]
pub fn level_percent(into: i64, needed: i64) -> f64 {
    if needed <= 0 {
        return 0.0;
    }
    // Both operands are XP counts well under 2^52, so the f64 mantissa
    // represents them exactly; and the result is a bar width, where a
    // sub-pixel error would not be observable anyway.
    #[allow(clippy::cast_precision_loss)]
    let raw = (into as f64 / needed as f64) * 100.0;
    raw.clamp(0.0, 100.0)
}

/// Percentage of a quest bar that should be filled.
#[must_use]
pub fn quest_percent(progress: i32, target: i32) -> f64 {
    if target <= 0 {
        return 100.0;
    }
    let raw = (f64::from(progress) / f64::from(target)) * 100.0;
    raw.clamp(0.0, 100.0)
}

/// What the viewer is allowed to put on the calendar.
///
/// Asked of the server directly rather than inferred from the events
/// already on screen. The page used to decide "you may schedule
/// something" by looking for an existing event you could manage, which
/// meant the very first event of a month could never be created: the
/// form only appeared once an event was already there.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CalendarRights {
    /// Whether the viewer may schedule association-wide events.
    pub association: bool,
    /// Tracks whose own sessions the viewer may schedule.
    pub tracks: Vec<String>,
    /// Whether the viewer may call a Bureau meeting.
    pub bureau: bool,
    /// Whether the viewer may schedule anything at all.
    pub any: bool,
}

/// One person on the association's Discord server, as the Bureau's
/// appointment screen lists them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DirectoryEntry {
    /// Snowflake — what an appointment is addressed to, since a handle
    /// can change and a display name need not be unique.
    pub discord_id: String,
    /// Discord handle.
    pub username: String,
    /// Name to show.
    pub display_name: String,
    /// Principal office, e.g. `Secretary` — the first in protocol order.
    pub bureau_role: Option<String>,
    /// Every office held, gamified title and plain name, for the table.
    pub bureau_label: Option<String>,
    /// Tracks this person leads or co-leads, e.g. `Responsable · VisualArt`.
    pub track_roles: Vec<String>,
    /// Whether they have opened the platform yet. An appointment reaches
    /// somebody who has not — it waits for them on their first login and
    /// is on Discord straight away — but the Bureau should know.
    pub signed_in: bool,
}

/// An event as the scheduling form submits it.
///
/// The form's nine fields travel as one value rather than nine
/// arguments. Beyond keeping the call sites readable, it means adding a
/// tenth field later is a change in one place instead of four.
///
/// Times arrive as the browser's `datetime-local` strings —
/// `2026-09-16T14:00` — and are parsed on the server, where the
/// association's timezone convention is decided once.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventDraft {
    /// Empty to create; an id to update that event.
    pub id: String,
    /// What it is called.
    pub title: String,
    /// Longer description; empty for none.
    pub description: String,
    /// `Session`, `Workshop`, `Jam`, `Meeting`, `Deadline`, `Showcase`.
    pub kind: String,
    /// Track identifier. Only meaningful when `audience` is `Track`.
    pub track: String,
    /// `Association`, `Track` or `Bureau`. Empty is read as `Association`.
    pub audience: String,
    /// Start, as `YYYY-MM-DDTHH:MM`.
    pub starts_at: String,
    /// End, as `YYYY-MM-DDTHH:MM`.
    pub ends_at: String,
    /// Room, campus, or a link; empty for none.
    pub location: String,
    /// XP handed to whoever scans in.
    pub xp_reward: i32,
}

/// One entry on the calendar.
///
/// Everything is pre-formatted on the server. The browser should not be
/// deciding how a French date reads, and more importantly it should not
/// be deciding *who may edit this* — `can_manage` is the server's answer
/// to that question, computed from the viewer's authority and the
/// event's track, so the page can hide a control it already knows the
/// server would refuse.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CalendarEvent {
    /// Row id.
    pub id: String,
    /// What it is called.
    pub title: String,
    /// Longer description, if there is one.
    pub description: Option<String>,
    /// `Session`, `Workshop`, `Jam`, `Meeting`, `Deadline`, `Showcase`.
    pub kind: String,
    /// French label for the kind.
    pub kind_label: String,
    /// Track identifier, or `None` when the event is not track-scoped.
    pub track: Option<String>,
    /// `Association`, `Track` or `Bureau`.
    pub audience: String,
    /// French label for the audience, for the badge on the card.
    pub audience_label: String,
    /// Track emoji, when scoped to a track.
    pub track_emoji: Option<String>,
    /// `YYYY-MM-DD`, so the month grid can bucket without parsing a date.
    pub day: String,
    /// `14:00 – 16:00`, or `14:00` when the event has no duration.
    pub time_label: String,
    /// Full date and time, for the detail panel.
    pub when_label: String,
    /// Room, campus, or a link.
    pub location: Option<String>,
    /// XP handed to whoever scans in.
    pub xp_reward: i32,
    /// How many members have scanned in.
    pub attendee_count: i64,
    /// Whether the event has been called off.
    pub cancelled: bool,
    /// Whether it has already finished.
    pub past: bool,
    /// Whether the viewer may edit or cancel it.
    pub can_manage: bool,
}

/// A member who scanned in at an event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventAttendee {
    /// Name to show.
    pub display_name: String,
    /// When they scanned in.
    pub when: String,
    /// XP they were credited.
    pub xp_rewarded: i32,
}

/// One member on an event's roll call.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RollEntry {
    /// Opaque key sent back when ticking them; never shown.
    pub key: String,
    /// Name to show.
    pub name: String,
    /// Discord username.
    pub username: String,
    /// Already present.
    pub present: bool,
    /// Marked by hand rather than scanned.
    pub manual: bool,
}

/// A freshly minted QR code for an event.
///
/// Carries the rendered SVG rather than the raw token, because the point
/// of generating one is to put it on a projector. The token is included
/// too for the rare case of reading it out loud.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QrTicket {
    /// Inline SVG, ready to drop into the page.
    pub svg: String,
    /// The link the code encodes.
    pub scan_url: String,
    /// When the code stops working, formatted.
    pub expires_label: String,
    /// Ceiling on claims, when one was set.
    pub max_scans: Option<i32>,
}

/// One member of a track, as the track board lists them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackMemberRow {
    /// Name to show.
    pub display_name: String,
    /// `Lead`, `CoLead`, `Mentor`, `Reviewer`, `Contributor`, `Observer`.
    pub role: String,
    /// French label for the role.
    pub role_label: String,
    /// XP earned inside this track.
    pub track_xp: i64,
    /// Chosen specialization, when set.
    pub specialization: Option<String>,
}

/// One project as it stands with respect to a single track.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackProjectRow {
    /// Project id.
    pub id: String,
    /// Project name.
    pub name: String,
    /// Project status.
    pub status: String,
    /// This track's verdict: `Pending`, `Approved`, `Rejected`, `NotApplicable`.
    pub verdict: String,
    /// This track's mark out of 100, when one was given.
    pub score: Option<i32>,
    /// Who rendered the verdict.
    pub reviewer_name: Option<String>,
    /// How many builds are attached.
    pub file_count: i64,
}

/// Everything one track's page shows.
// No `Eq`: the average mark is a float, and an average is exactly the
// kind of value that should never be compared for exact equality anyway.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrackBoard {
    /// Canonical identifier.
    pub id: String,
    /// Emoji.
    pub emoji: String,
    /// Theme colour.
    pub color: String,
    /// Canonical specializations.
    pub specializations: Vec<String>,
    /// Whether the viewer belongs to this track.
    pub joined: bool,
    /// The viewer's role in it, when they belong.
    pub my_role: Option<String>,
    /// Whether the viewer may render verdicts for this track.
    pub can_review: bool,
    /// Whether the viewer may schedule this track's sessions.
    pub can_manage_events: bool,
    /// Total XP the track has pooled.
    pub total_xp: i64,
    /// Members, strongest role first.
    pub members: Vec<TrackMemberRow>,
    /// Projects this track has a say in.
    pub projects: Vec<TrackProjectRow>,
    /// The track's own upcoming sessions.
    pub events: Vec<CalendarEvent>,
    /// Average of the marks this track has given, when it has given any.
    pub average_score: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_xp_in_groups_of_three() {
        assert_eq!(format_xp(0), "0");
        assert_eq!(format_xp(999), "999");
        assert_eq!(format_xp(1_000), "1\u{202f}000");
        assert_eq!(format_xp(12_345), "12\u{202f}345");
        assert_eq!(format_xp(1_234_567), "1\u{202f}234\u{202f}567");
    }

    #[test]
    fn formats_negative_xp() {
        // Manual revokes are negative and must still read correctly.
        assert_eq!(format_xp(-1_500), "-1\u{202f}500");
    }

    #[test]
    fn formats_byte_counts_for_people() {
        assert_eq!(format_bytes(0), "0 o");
        assert_eq!(format_bytes(512), "512 o");
        assert_eq!(format_bytes(2048), "2,0 Ko");
        assert_eq!(format_bytes(44_346_573), "42,3 Mo");
        assert_eq!(format_bytes(3_221_225_472), "3,0 Go");
    }

    #[test]
    fn a_negative_size_does_not_produce_nonsense() {
        // The column is BIGINT and constrained positive, but a decode
        // slip should read oddly rather than panic or print "-4,0 Go".
        assert_eq!(format_bytes(-1), "-1 o");
    }

    #[test]
    fn level_percent_is_clamped() {
        assert!((level_percent(0, 100) - 0.0).abs() < f64::EPSILON);
        assert!((level_percent(50, 100) - 50.0).abs() < f64::EPSILON);
        assert!((level_percent(150, 100) - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn level_percent_survives_a_zero_denominator() {
        // Never divide by zero just because a level table is odd.
        assert!((level_percent(10, 0) - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn quest_percent_treats_a_zero_target_as_done() {
        assert!((quest_percent(0, 0) - 100.0).abs() < f64::EPSILON);
        assert!((quest_percent(1, 4) - 25.0).abs() < f64::EPSILON);
        assert!((quest_percent(9, 4) - 100.0).abs() < f64::EPSILON);
    }
}

// ---------------------------------------------------------------------------
// Involvement
// ---------------------------------------------------------------------------

/// One axis of the involvement score.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvolvementAxis {
    /// "Production", "Présence"…
    pub label: String,
    /// Points earned; `None` when the axis could not be earned (no session held).
    pub points: Option<u32>,
    /// Points available.
    pub max: u32,
}

/// One month of a member's involvement.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvolvementMonth {
    /// "novembre 2026".
    pub label: String,
    /// The month in progress, measured over its last 30 days.
    pub current: bool,
    /// Score out of 100.
    pub score: u32,
    /// Level kept that month.
    pub level: u8,
}

/// A member's involvement for the school year, and what the sheet prints.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvolvementView {
    /// Discord username: how the Bureau names them.
    pub username: String,
    /// First name, as they typed it.
    pub first_name: Option<String>,
    /// Last name.
    pub last_name: Option<String>,
    /// Tek1…Tek5, MSc, Autre.
    pub promotion: Option<String>,
    /// "2026-2027".
    pub school_year: String,
    /// Offices and track titles that guarantee a floor.
    pub responsibilities: Vec<String>,
    /// Score of the month in progress.
    pub current_score: Option<u32>,
    /// Level of the month in progress.
    pub current_level: Option<u8>,
    /// Points still needed for the next level, this month.
    pub to_next: Option<u32>,
    /// This month's score, axis by axis.
    pub axes: Vec<InvolvementAxis>,
    /// What would raise the score most, in plain words.
    pub hints: Vec<String>,
    /// The months of the year so far.
    pub months: Vec<InvolvementMonth>,
    /// Lowest level their responsibilities allow.
    pub floor: u8,
    /// Average of the months, before any decision.
    pub computed_level: Option<u8>,
    /// Level forced by the President or the Vice-President.
    pub forced_level: Option<u8>,
    /// Why.
    pub force_reason: Option<String>,
    /// Remarks printed on the sheet.
    pub remarks: Option<String>,
    /// Guaranteed maximal involvement: the President, the Vice-President
    /// and the members they named. The analysis above stays as computed.
    pub maximal: bool,
    /// Granted by name, so the President or the Vice-President can lift it
    /// (the two offices hold it by right).
    pub maximal_by_name: bool,
    /// The level that counts.
    pub level: Option<u8>,
    /// Credits recommended, out of 3.
    pub credits: u8,
}

/// The Bureau's involvement board.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvolvementBoard {
    /// "2026-2027".
    pub school_year: String,
    /// The viewer may force levels and write remarks (President, Vice-President).
    pub can_decide: bool,
    /// Every member.
    pub rows: Vec<InvolvementView>,
}

// ---------------------------------------------------------------------------
// Game jams
// ---------------------------------------------------------------------------

/// A jam, as listed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamCard {
    /// Row id, for the link.
    pub id: String,
    /// Title.
    pub title: String,
    /// `Registration`, `Running`, `Voting`, `Deliberation`, `Results`.
    pub phase: String,
    /// The phase in words.
    pub phase_label: String,
    /// The theme, once revealed.
    pub theme: Option<String>,
    /// Start, in Bénin time.
    pub starts: String,
    /// Submissions close.
    pub ends: String,
    /// Voting closes.
    pub voting_ends: String,
    /// Time left in the current phase: "2 j restants".
    pub time_left: Option<String>,
    /// Teams registered.
    pub teams: i64,
    /// Games handed in.
    pub entries: i64,
}

/// The jams page.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamsView {
    /// The viewer may take part (a member).
    pub is_member: bool,
    /// The viewer may organise jams (the Bureau).
    pub can_organise: bool,
    /// Every jam, the latest first.
    pub jams: Vec<JamCard>,
}

/// A reward category.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamCategoryItem {
    /// Row id, for voting.
    pub id: String,
    /// Name.
    pub name: String,
    /// What the winners receive besides XP.
    pub reward: Option<String>,
    /// XP for each member of the winning team.
    pub xp_reward: i32,
    /// `Judged` (jury and votes), `Overall` (worked out) or `Public` (votes).
    pub kind: String,
    /// Share of the overall category.
    pub weight: i16,
}

/// Somebody on the special jury, for the Bureau.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JurorItem {
    /// Row id, to remove them.
    pub id: String,
    /// Name.
    pub name: String,
    /// Their private link, to send them.
    pub link: String,
    /// When they confirmed.
    pub accepted: Option<String>,
    /// Scores given, out of those expected.
    pub progress: String,
}

/// A special juror's own page.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct JuryView {
    /// The jam.
    pub card: JamCard,
    /// The juror's name.
    pub name: String,
    /// They confirmed.
    pub accepted: bool,
    /// What the jam is about.
    pub description: Option<String>,
    /// Every category, to explain how the jam is decided.
    pub categories: Vec<JamCategoryItem>,
    /// Games handed in, once the vote opens.
    pub games: Vec<JamTeamItem>,
    /// The juror's own scores.
    pub scores: Vec<JamScore>,
    /// Winners, once published.
    pub results: Vec<JamResult>,
}

/// A game handed in.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamEntryItem {
    /// Title.
    pub title: String,
    /// What it is.
    pub description: Option<String>,
    /// A link to play or download it.
    pub url: Option<String>,
    /// The uploaded file's name and size, if any.
    pub file: Option<String>,
    /// When it was handed in.
    pub when: String,
}

/// A team.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamTeamItem {
    /// Row id, for voting and the download link.
    pub id: String,
    /// Name.
    pub name: String,
    /// Members, by Discord username.
    pub members: Vec<String>,
    /// The viewer is in it.
    pub mine: bool,
    /// Its game, if handed in.
    pub entry: Option<JamEntryItem>,
}

/// One of the viewer's scores.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamScore {
    /// Team voted for.
    pub team_id: String,
    /// Category.
    pub category_id: String,
    /// 1 to 5.
    pub score: u8,
}

/// A category's winner.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamResult {
    /// Category.
    pub category: String,
    /// What it rewards.
    pub reward: Option<String>,
    /// XP it paid.
    pub xp_reward: i32,
    /// Winning team, or `None` when nobody voted.
    pub team: Option<String>,
    /// Its members.
    pub members: Vec<String>,
    /// Final score out of 5, as text.
    pub score: Option<String>,
    /// Every game, best first, with the jury's result and the votes'.
    pub ranking: Vec<String>,
}

/// One jam, as its page shows it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct JamView {
    /// The jam.
    pub card: JamCard,
    /// What it is about.
    pub description: Option<String>,
    /// Rules.
    pub rules: Option<String>,
    /// The slides' name and size, when the viewer may download them.
    pub support: Option<String>,
    /// Largest team.
    pub max_team_size: i16,
    /// XP for everybody who hands in a game.
    pub participation_xp: i32,
    /// Reward categories.
    pub categories: Vec<JamCategoryItem>,
    /// Teams.
    pub teams: Vec<JamTeamItem>,
    /// The viewer may take part.
    pub is_member: bool,
    /// The viewer organises (the Bureau): invites the jury, publishes.
    pub can_organise: bool,
    /// Special jurors who confirmed.
    pub jury_size: usize,
    /// The special jury, for the Bureau.
    pub jurors: Vec<JurorItem>,
    /// The viewer's own scores.
    pub my_scores: Vec<JamScore>,
    /// Winners, once published.
    pub results: Vec<JamResult>,
}

/// What the caller may create: the tracks they may attach a project to,
/// and whether they may open one to every member.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectCreationRights {
    /// Track identifiers, in the canonical order.
    pub tracks: Vec<String>,
    /// May open a project to every member.
    pub open_to_all: bool,
    /// The caller has linked a GitHub account.
    pub has_github: bool,
}

/// Where a member stands with GitHub, for the Bureau's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubRosterEntry {
    /// Name shown on the platform.
    pub name: String,
    /// Discord username.
    pub username: String,
    /// Linked GitHub login, if any.
    pub github: Option<String>,
    /// `missing`, `invited`, `member`, or `unknown` when GitHub could not
    /// be asked.
    pub status: String,
}
