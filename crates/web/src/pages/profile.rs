//! Profile — the member's record, as a detail page.
//!
//! Every title held (office, member title, track titles, in that order), the
//! XP bar to the next title, the streak, the tracks, the badges and the
//! ledger of what they did. It prints to a clean PDF: a record worth
//! something outside the club.

use gamecloud_shared::roles::{GlobalRank, TrackRole};
use leptos::prelude::*;

use crate::{
    api::{format_xp, level_percent, BadgeItem, SheetView, TrackView, XpEntry},
    components::ui::{
        vocab::{badge_icon, plain_title, role_title, track_icon_by_id, track_name},
        xp::{rank_percent, streak_caption, xp_caption},
        Avatar, AvatarSize, Button, ButtonKind, ButtonLink, Card, CardGrid, Cluster, DenseList, EmptyState, ErrorState, Fact,
        Facts, Field, Form, FormActions, Icon, IconName, ListRow, Notice, NoticeKind, Page, Panel, Quote, PageHeader, PageSkeleton, Pattern, RowValue,
        Section, SegmentedControl, SignInState, Stack, StreakMarks, Tag, TagKind, TabPanel, TitleLadder, XpProgress,
        segment_with_icon,
    },
    server_fns::{get_my_rights, get_sheet, set_github_account},
};

/// The member's tracks, each with the bar to its next title.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn Tracks(
    /// Tracks joined.
    tracks: Vec<TrackView>,
) -> impl IntoView {
    if tracks.is_empty() {
        return view! {
            <EmptyState icon=IconName::Compass title="Aucune track rejointe" body="Une track, et l'XP de track commence à compter.">
                <ButtonLink href="/tracks" icon=IconName::Plus>"Choisir mes tracks"</ButtonLink>
            </EmptyState>
        }
        .into_any();
    }
    view! {
        <DenseList label="Tracks">
            {tracks
                .into_iter()
                .map(|t| {
                    let lead = view! { <Icon name=track_icon_by_id(&t.id).unwrap_or(IconName::Compass) /> }.into_any();
                    let title = role_title(&t.role);
                    let meta = t.specialization.map_or_else(|| title.to_string(), |s| format!("{title} · {s}"));
                    let end = view! { <RowValue text=format!("{} XP", format_xp(t.xp)) /> }.into_any();
                    // From Mentor up, titles are appointed: no bar.
                    let progress = TrackRole::next_milestone(&t.role).map(|(next, floor, target)| {
                        let pct = level_percent((t.xp - floor).max(0), target - floor);
                        let caption = format!("{} XP avant {}", format_xp((target - t.xp).max(0)), plain_title(next));
                        view! { <XpProgress percent=pct caption /> }
                    });
                    view! { <ListRow lead title=track_name(&t.id) meta end>{progress}</ListRow> }
                })
                .collect_view()}
        </DenseList>
    }
    .into_any()
}

/// What the member may do on the platform, and what grants each right.
///
/// Asked of the server rather than worked out here, and computed there
/// from the same permission matrix every action is checked against — so
/// this list cannot promise something the platform then refuses. An
/// appointment shows up on the member's next page load.
#[component]
fn Rights() -> impl IntoView {
    let rights = Resource::new(|| (), |()| async { get_my_rights().await });
    view! {
        <Suspense fallback=|| ()>
            {move || rights.get().and_then(Result::ok).map(|list| {
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Compass
                            title="Pas de responsabilité pour l'instant"
                            body="Tu peux déjà tout consulter, rejoindre des tracks, scanner les présences et gagner de l'XP. Les droits de création et de gestion viennent avec le rang, une nomination ou un office." />
                    }.into_any();
                }
                view! {
                    <DenseList label="Mes droits">
                        {list.into_iter().map(|r| view! {
                            <ListRow lead=view! { <Icon name=IconName::CheckCircle /> }.into_any()
                                title=r.what meta=r.because />
                        }).collect_view()}
                    </DenseList>
                }.into_any()
            })}
        </Suspense>
    }
}

/// The member's GitHub account: what credits their commits, invites them
/// into the association's organisation and opens their project
/// repositories to them.
#[component]
fn GithubAccount(
    /// The login already linked, if any.
    current: Option<String>,
) -> impl IntoView {
    let (login, set_login) = signal(current.clone().unwrap_or_default());
    let (linked, set_linked) = signal(current);
    let save = Action::new(move |value: &String| {
        let value = value.clone();
        async move { set_github_account(value).await }
    });
    let feedback = Memo::new(move |_| {
        save.value().get().map(|r| {
            r.map_err(|e| {
                let e = e.to_string();
                e.split_once("server function: ").map_or(e.clone(), |(_, m)| m.to_string())
            })
        })
    });
    Effect::new(move |_| {
        if let Some(Ok(_)) = save.value().get() {
            set_linked.set(Some(login.get_untracked().trim().to_string()));
        }
    });
    view! {
        <Section title="Compte GitHub"
            lead="Il sert à créditer tes commits en XP, à t'inviter dans l'organisation GitHub de l'association et à t'ouvrir les dépôts des projets de tes tracks.">
            <Form on:submit=move |ev| {
                ev.prevent_default();
                if !login.get().trim().is_empty() {
                    save.dispatch(login.get());
                }
            }>
                <Field id="profil-github" label="Nom d'utilisateur GitHub" hint="Ou le lien de ton profil GitHub.">
                    <input id="profil-github" class="ui-control" type="text" placeholder="mon-pseudo"
                        autocomplete="username"
                        prop:value=move || login.get() on:input=move |ev| set_login.set(event_target_value(&ev)) />
                </Field>
                <FormActions>
                    <Button kind=ButtonKind::Primary button_type="submit" icon=IconName::Check
                        disabled=Signal::derive(move || save.pending().get())>
                        {move || if save.pending().get() {
                            "Enregistrement…"
                        } else if linked.get().is_some() {
                            "Changer de compte"
                        } else {
                            "Lier mon compte"
                        }}
                    </Button>
                </FormActions>
            </Form>
            {move || match feedback.get() {
                Some(Ok(m)) => view! { <Notice kind=NoticeKind::Success>{m}</Notice> }.into_any(),
                Some(Err(m)) => view! { <Notice kind=NoticeKind::Error>{m}</Notice> }.into_any(),
                None => linked.get().map(|l| view! {
                    <p class="ui-meta">{format!("Compte lié : {l}")}</p>
                }).into_any(),
            }}
        </Section>
    }
}

/// Every badge, earned ones first; the others show what is worth doing.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn Badges(
    /// The catalogue, flagged.
    badges: Vec<BadgeItem>,
) -> impl IntoView {
    let mut badges = badges;
    badges.sort_by_key(|b| !b.held);
    view! {
        <CardGrid>
            {badges
                .into_iter()
                .map(|b| {
                    let kicker = if b.held { "Obtenu" } else { "À débloquer" };
                    view! {
                        <Card kicker icon=badge_icon(&b.id) title=plain_title(&b.title).to_string()
                            meta=b.description achieved=b.held locked=!b.held />
                    }
                })
                .collect_view()}
        </CardGrid>
    }
}

/// Recent ledger lines.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn History(
    /// Lines, newest first.
    entries: Vec<XpEntry>,
) -> impl IntoView {
    if entries.is_empty() {
        return view! {
            <EmptyState icon=IconName::Lightning title="Rien pour l'instant"
                body="Pousse du code, viens à une séance ou relis le projet de quelqu'un." />
        }
        .into_any();
    }
    view! {
        <DenseList label="Activité récente">
            {entries
                .into_iter()
                .map(|e| {
                    let mut meta = format!("{} · {}", e.when, e.source);
                    if let Some(track) = &e.track {
                        meta.push_str(" · ");
                        meta.push_str(&track_name(track));
                    }
                    let title = e.description.unwrap_or_else(|| e.source.clone());
                    let end = view! { <RowValue text=format!("{:+} XP", e.amount) /> }.into_any();
                    view! { <ListRow title meta end /> }
                })
                .collect_view()}
        </DenseList>
    }
    .into_any()
}

/// The profile, once loaded.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn SheetBody(
    /// The sheet.
    sheet: SheetView,
) -> impl IntoView {
    let me = sheet.me;
    // Every title held, most important first: office, member title, tracks.
    let offices: Vec<String> = me.office_titles.iter().map(|o| plain_title(o).to_string()).collect();
    let title = plain_title(&me.rank_title).to_string();
    // Track titles above the first one are named one by one; the tracks a
    // member only observes are counted in a single tag, not seven.
    let observer = role_title("Observer");
    let mut track_titles: Vec<String> = sheet
        .tracks
        .iter()
        .filter(|t| role_title(&t.role) != observer)
        .map(|t| format!("{} · {}", role_title(&t.role), track_name(&t.id)))
        .collect();
    match sheet.tracks.iter().filter(|t| role_title(&t.role) == observer).count() {
        0 => {}
        1 => track_titles.extend(
            sheet
                .tracks
                .iter()
                .filter(|t| role_title(&t.role) == observer)
                .map(|t| format!("{observer} · {}", track_name(&t.id))),
        ),
        n => track_titles.push(format!("{observer} · {n} tracks")),
    }
    let next_title = me.next_rank_title.as_deref().map_or_else(|| "—".to_string(), |t| plain_title(t).to_string());
    let place = me.is_member.then_some(me.leaderboard_position).flatten().map(|p| format!("{p}ᵉ"));
    let held = sheet.badges.iter().filter(|b| b.held).count();
    let total = sheet.badges.len();
    let rank = GlobalRank::parse(&me.global_rank);
    let (percent, caption, streak) = (rank_percent(&me), xp_caption(&me), streak_caption(&me));
    let (tab, set_tab) = signal("titres".to_string());
    let (name, avatar, total_xp, streak_days) = (me.display_name.clone(), me.avatar_url.clone(), format_xp(me.xp_total), me.streak_days);
    let github = me.github_username.clone();

    view! {
        <Page pattern=Pattern::Detail>
            <PageHeader title=name.clone() lead="Ton parcours dans l'association, prêt à joindre à une candidature.">
                <Button icon=IconName::Printer attr:onclick="window.print()">"Imprimer ou enregistrer en PDF"</Button>
            </PageHeader>
            <Panel><Stack>
                <Cluster>
                    <Avatar name src=avatar size=AvatarSize::Large />
                    {offices.into_iter().map(|o| view! { <Tag>{o}</Tag> }).collect_view()}
                    <Tag kind=TagKind::Accent>{title}</Tag>
                    {track_titles.into_iter().map(|t| view! { <Tag>{t}</Tag> }).collect_view()}
                </Cluster>
                <XpProgress percent caption />
                <Cluster>
                    <StreakMarks days=streak_days />
                    <span class="ui-meta">{streak}</span>
                </Cluster>
                <Facts>
                    <Fact label="XP total" value=total_xp />
                    <Fact label="Titre suivant" value=next_title />
                    {place.map(|p| view! { <Fact label="Classement" value=p /> })}
                </Facts>
            </Stack></Panel>
            <GithubAccount current=github />
            <SegmentedControl label="Sections du profil" options=vec![
                segment_with_icon("titres", "Titres", IconName::Crown),
                segment_with_icon("tracks", "Tracks", IconName::Compass),
                segment_with_icon("badges", "Badges", IconName::Medal),
                segment_with_icon("implication", "Implication", IconName::Medal),
                segment_with_icon("droits", "Mes droits", IconName::Key),
                segment_with_icon("activite", "Activité", IconName::Lightning),
            ] value=tab on_change=Callback::new(move |t| set_tab.set(t)) />
            <TabPanel active=Signal::derive(move || tab.get() == "titres")>
                <Section title="Échelle des titres"><TitleLadder current=rank /></Section>
            </TabPanel>
            <TabPanel active=Signal::derive(move || tab.get() == "tracks")>
                <Section title="Tracks"><Tracks tracks=sheet.tracks /></Section>
            </TabPanel>
            <TabPanel active=Signal::derive(move || tab.get() == "badges")>
                <Section title="Badges" meta=format!("{held} / {total}")><Badges badges=sheet.badges /></Section>
            </TabPanel>
            <TabPanel active=Signal::derive(move || tab.get() == "implication")>
                <crate::pages::involvement::MyInvolvementPanel />
            </TabPanel>
            <TabPanel active=Signal::derive(move || tab.get() == "droits")>
                <Section title="Mes droits" lead="Ce que tu peux faire sur la plateforme, et ce qui te le donne."><Rights /></Section>
            </TabPanel>
            <TabPanel active=Signal::derive(move || tab.get() == "activite")>
                <Section title="Activité récente"><History entries=sheet.recent_xp /></Section>
            </TabPanel>
            <Quote salt=3 shuffle=true />
        </Page>
    }
}

/// Profile page.
#[component]
pub fn ProfilePage() -> impl IntoView {
    let sheet = Resource::new(|| (), |()| async { get_sheet().await });
    view! {
        <Suspense fallback=|| view! { <Page pattern=Pattern::Detail><PageSkeleton /></Page> }>
            {move || sheet.get().map(|result| match result {
                Err(_) => view! {
                    <Page pattern=Pattern::Detail>
                        <PageHeader title="Profil" />
                        <ErrorState message="Impossible de charger ton profil." on_retry=Callback::new(move |()| sheet.refetch()) />
                    </Page>
                }
                .into_any(),
                Ok(None) => view! {
                    <Page pattern=Pattern::Detail>
                        <PageHeader title="Profil" />
                        <SignInState what="voir ton profil" />
                    </Page>
                }
                .into_any(),
                Ok(Some(sheet)) => view! { <SheetBody sheet /> }.into_any(),
            })}
        </Suspense>
    }
}
