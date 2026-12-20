//! Game jams — the list, and one jam from registration to results.
//!
//! `/jams` lists every jam as a card; the Bureau opens one there. `/jams/:id`
//! follows a jam through its phases (registration, the jam, the vote, the
//! results): the theme once revealed, the reward categories, the viewer's
//! team and their game, every team, the vote, then the winners.

use std::collections::BTreeSet;

use leptos::prelude::*;
use leptos_router::hooks::{use_params_map, use_query_map};

use crate::{
    api::{JamCard, JamCategoryItem, JamResult, JamScore, JamTeamItem, JamView, JurorItem, JuryView},
    components::ui::{
        Button, ButtonKind, ButtonLink, Card, CardGrid, Cluster, DenseList, EmptyState, ErrorState,
        ErrorText, Fact, Facts, Field, Form, FormActions, IconName, Journey, ListRow, Notice,
        NoticeKind, Page, PageHeader, Panel, Pattern, RowText, RowValue, RowsSkeleton, Section,
        SignInState, StepState, Tag, TagKind,
    },
    pages::admin::{Directory, MemberSuggestions, MEMBERS_LIST},
    server_fns::{
        accept_jury, add_jam_member, create_jam, create_jam_team, delete_jam, delete_jam_support, enrol_in_jam, get_directory, get_jury, invite_juror, jury_vote, remove_juror, get_jam, get_jams, leave_jam_team,
        publish_jam, vote_jam,
    },
};

/// Suggested categories for a new jam: "Nom | récompense | XP | poids", one per line.
const DEFAULT_CATEGORIES: &str = "Originalité | | 200 | 25\nDirection artistique | | 200 | 20\nGameplay | | 200 | 35\nFinition | | 200 | 20\nMeilleur jeu | Badge Champion de la Jam | 300\nCoup de cœur du public | | 150";

fn phase_journey(phase: &str) -> Vec<(&'static str, StepState)> {
    use StepState::{Current, Done, Todo};
    let at = match phase {
        "Registration" => 0,
        "Running" => 1,
        "Voting" | "Deliberation" => 2,
        _ => 3,
    };
    ["Inscriptions", "Jam en cours", "Vote", "Résultats"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let state = if i < at || (i == 3 && at == 3) {
                Done
            } else if i == at {
                Current
            } else {
                Todo
            };
            (name, state)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// /jams
// ---------------------------------------------------------------------------

/// `/jams`: every jam.
#[component]
pub fn JamsPage() -> impl IntoView {
    let jams = Resource::new(|| (), |()| async { get_jams().await });
    let (opening, set_opening) = signal(false);
    view! {
        <Page pattern=Pattern::Grid>
            <PageHeader title="Game jams" lead="Un thème, une date limite, des équipes : fais un jeu, rends-le, puis vote pour celui des autres.">
                <Suspense fallback=|| ()>
                    {move || jams.get().and_then(Result::ok).filter(|v| v.can_organise).map(|_| view! {
                        <Button kind=ButtonKind::Primary icon=IconName::Plus on:click=move |_| set_opening.update(|o| *o = !*o)>
                            "Organiser une jam"
                        </Button>
                    })}
                </Suspense>
            </PageHeader>
            <Show when=move || opening.get()>
                <Section title="Organiser une jam" lead="Le thème reste caché jusqu'au début. Les horaires s'entendent comme tu les saisis.">
                    <CreateJamForm on_created=Callback::new(move |()| { set_opening.set(false); jams.refetch(); }) />
                </Section>
            </Show>
            <Suspense fallback=|| view! { <RowsSkeleton rows=3 /> }>
                {move || jams.get().map(|result| match result {
                    Err(_) => view! { <SignInState what="voir les game jams" /> }.into_any(),
                    Ok(v) if !v.is_member && !v.can_organise => view! {
                        <EmptyState icon=IconName::LockSimple title="Réservé aux membres" body="Les game jams sont ouvertes aux membres de l'association." />
                    }.into_any(),
                    Ok(v) if v.jams.is_empty() => view! {
                        <EmptyState icon=IconName::GameController title="Aucune jam pour l'instant" body="La prochaine sera annoncée ici et sur Discord." />
                    }.into_any(),
                    Ok(v) => view! {
                        <CardGrid>
                            {v.jams.into_iter().map(|j| view! { <JamCardView jam=j /> }).collect_view()}
                        </CardGrid>
                    }.into_any(),
                })}
            </Suspense>
        </Page>
    }
}

#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn JamCardView(jam: JamCard) -> impl IntoView {
    let meta = format!("{} équipes, {} jeux rendus", jam.teams, jam.entries);
    let body = jam.theme.clone().map_or_else(
        || format!("Thème dévoilé le {}.", jam.starts),
        |t| format!("Thème : {t}"),
    );
    let dates = format!("Rendus jusqu'au {}. Vote jusqu'au {}.", jam.ends, jam.voting_ends);
    let kicker = match &jam.time_left {
        Some(left) => format!("{}, {left}", jam.phase_label),
        None => jam.phase_label.clone(),
    };
    view! {
        <Card kicker title=jam.title.clone() icon=IconName::GameController href=format!("/jams/{}", jam.id) meta>
            <RowText text=body />
            <RowText text=dates />
        </Card>
    }
}

#[component]
fn CreateJamForm(on_created: Callback<()>) -> impl IntoView {
    let fields: [(RwSignal<String>, &str); 10] = [
        (RwSignal::new(String::new()), "title"),
        (RwSignal::new(String::new()), "theme"),
        (RwSignal::new(String::new()), "description"),
        (RwSignal::new(String::new()), "rules"),
        (RwSignal::new(String::new()), "starts"),
        (RwSignal::new(String::new()), "ends"),
        (RwSignal::new(String::new()), "voting_ends"),
        (RwSignal::new("4".to_string()), "team"),
        (RwSignal::new("100".to_string()), "xp"),
        (RwSignal::new(DEFAULT_CATEGORIES.to_string()), "categories"),
    ];
    let [title, theme, description, rules, starts, ends, voting, team, xp, cats] = fields.map(|(s, _)| s);
    let (error, set_error) = signal(Option::<String>::None);
    let create = Action::new(move |(): &()| async move {
        create_jam(
            title.get_untracked(),
            description.get_untracked(),
            rules.get_untracked(),
            theme.get_untracked(),
            starts.get_untracked(),
            ends.get_untracked(),
            voting.get_untracked(),
            team.get_untracked().parse().unwrap_or(4),
            xp.get_untracked().parse().unwrap_or(100),
            cats.get_untracked(),
        )
        .await
    });
    Effect::new(move |_| {
        if let Some(result) = create.value().get() {
            match result {
                Ok(_) => {
                    set_error.set(None);
                    on_created.run(());
                }
                Err(e) => set_error.set(Some(e.to_string())),
            }
        }
    });
    let text = |id: &'static str, label: &'static str, s: RwSignal<String>, wide: bool, kind: &'static str| {
        view! {
            <Field id=id label=label wide=wide>
                <input id=id class="ui-control" type=kind required=true
                    prop:value=move || s.get() on:input=move |ev| s.set(event_target_value(&ev)) />
            </Field>
        }
    };
    view! {
        {move || error.get().map(|message| view! { <ErrorText message /> })}
        <Form on:submit=move |ev| { ev.prevent_default(); create.dispatch(()); }>
            {text("jam-titre", "Titre", title, true, "text")}
            {text("jam-theme", "Thème (caché jusqu'au début)", theme, true, "text")}
            <Field id="jam-description" label="Présentation (optionnel)" wide=true>
                <textarea id="jam-description" class="ui-control" rows="2" maxlength="2000"
                    prop:value=move || description.get() on:input=move |ev| description.set(event_target_value(&ev))></textarea>
            </Field>
            <Field id="jam-regles" label="Règles (optionnel)" wide=true>
                <textarea id="jam-regles" class="ui-control" rows="3" maxlength="4000"
                    prop:value=move || rules.get() on:input=move |ev| rules.set(event_target_value(&ev))></textarea>
            </Field>
            {text("jam-debut", "Début", starts, false, "datetime-local")}
            {text("jam-fin", "Fin des rendus", ends, false, "datetime-local")}
            {text("jam-vote", "Fin du vote", voting, false, "datetime-local")}
            {text("jam-equipe", "Taille maximale d'une équipe", team, false, "number")}
            {text("jam-xp", "XP de participation", xp, false, "number")}
            <Field id="jam-categories" label="Catégories de récompense" wide=true
                hint="Une par ligne : nom | récompense | XP | poids. « Meilleur jeu » se calcule à partir des autres selon leur poids ; « Coup de cœur » dépend des votes seuls.">
                <textarea id="jam-categories" class="ui-control" rows="5" aria-describedby="jam-categories-hint"
                    prop:value=move || cats.get() on:input=move |ev| cats.set(event_target_value(&ev))></textarea>
            </Field>
            <FormActions>
                <Button kind=ButtonKind::Primary button_type="submit" icon=IconName::GameController
                    disabled=Signal::derive(move || create.pending().get())>
                    {move || if create.pending().get() { "Ouverture…" } else { "Ouvrir la jam" }}
                </Button>
            </FormActions>
        </Form>
    }
}

// ---------------------------------------------------------------------------
// /jams/:id
// ---------------------------------------------------------------------------

/// `/jams/:id`: one jam.
#[component]
pub fn JamPage() -> impl IntoView {
    let params = use_params_map();
    let query = use_query_map();
    let id = move || params.read().get("id").unwrap_or_default();
    let jam = Resource::new(id, |id| async move { get_jam(id).await });
    let refresh = Callback::new(move |()| jam.refetch());
    view! {
        <Page pattern=Pattern::Detail>
            {move || query.read().get("ok").map(|what| {
                let message = if what == "support" {
                    "Support en ligne."
                } else {
                    "Jeu rendu. Tu peux le remplacer jusqu'à la fin des rendus."
                };
                view! { <Notice kind=NoticeKind::Success>{message}</Notice> }
            })}
            {move || query.read().get("erreur").map(|e| view! { <Notice kind=NoticeKind::Error>{e}</Notice> })}
            <Suspense fallback=|| view! { <RowsSkeleton rows=5 /> }>
                {move || jam.get().map(|result| match result {
                    Err(e) => view! {
                        <PageHeader title="Game jam" />
                        <ErrorState message=e.to_string() on_retry=Callback::new(move |()| jam.refetch()) />
                    }.into_any(),
                    Ok(v) => view! { <JamBody jam=v on_changed=refresh /> }.into_any(),
                })}
            </Suspense>
        </Page>
    }
}

#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn JamBody(jam: JamView, on_changed: Callback<()>) -> impl IntoView {
    let phase = jam.card.phase.clone();
    let id = StoredValue::new(jam.card.id.clone());
    let (error, set_error) = signal(Option::<String>::None);
    let publish = Action::new(move |(): &()| async move { publish_jam(id.get_value()).await });
    let remove = Action::new(move |(): &()| async move { delete_jam(id.get_value()).await });
    Effect::new(move |_| {
        if let Some(r) = publish.value().get() {
            match r {
                Ok(()) => on_changed.run(()),
                Err(e) => set_error.set(Some(e.to_string())),
            }
        }
    });
    Effect::new(move |_| {
        if let Some(r) = remove.value().get() {
            match r {
                Ok(()) => {
                    if let Some(w) = web_sys_window() {
                        let _ = w.location().set_href("/jams");
                    }
                }
                Err(e) => set_error.set(Some(e.to_string())),
            }
        }
    });

    let actions = jam.can_organise.then(|| match phase.as_str() {
        "Deliberation" => view! {
            <Button kind=ButtonKind::Primary icon=IconName::Trophy disabled=Signal::derive(move || publish.pending().get())
                on:click=move |_| { publish.dispatch(()); }>"Publier les résultats"</Button>
        }.into_any(),
        "Registration" => view! {
            <Button kind=ButtonKind::Ghost icon=IconName::Trash disabled=Signal::derive(move || remove.pending().get())
                on:click=move |_| { remove.dispatch(()); }>"Supprimer la jam"</Button>
        }.into_any(),
        _ => ().into_any(),
    });

    let theme = match jam.card.theme.clone() {
        Some(t) => view! {
            <section class="ui-hero-panel" aria-label="Thème">
                <span class="ui-label">"Thème"</span>
                <h2 class="ui-display">{t}</h2>
            </section>
        }.into_any(),
        None => view! {
            <Notice>{format!("Le thème sera dévoilé le {}, au début de la jam.", jam.card.starts)}</Notice>
        }.into_any(),
    };
    let about = jam.description.clone().map(|d| view! { <Section title="À propos"><p class="ui-body ui-pre">{d}</p></Section> });
    let support = (jam.support.is_some() || jam.can_organise).then(|| view! {
        <Support jam_id=jam.card.id.clone() file=jam.support.clone() can_organise=jam.can_organise
            before_start=phase == "Registration" on_changed />
    });
    let my_team = jam.teams.iter().find(|t| t.mine).cloned();
    let teams_open = matches!(phase.as_str(), "Registration" | "Running");
    let voting = phase == "Voting";

    let title = jam.card.title.clone();
    let (starts, ends, voting_ends) = (jam.card.starts.clone(), jam.card.ends.clone(), jam.card.voting_ends.clone());
    let results = (phase == "Results").then(|| view! { <Results results=jam.results.clone() /> });
    let how = (phase != "Results").then(|| view! { <HowToScore categories=jam.categories.clone() /> });
    let jury = jam.can_organise.then(|| view! {
        <SpecialJury jam_id=jam.card.id.clone() jurors=jam.jurors.clone()
            open=matches!(phase.as_str(), "Registration" | "Running" | "Voting") on_changed />
    });
    let jury_size = match jam.jury_size {
        0 => "Pas encore annoncé".to_string(),
        1 => "1 personne".to_string(),
        n => format!("{n} personnes"),
    };
    let vote = voting.then(|| view! { <Vote jam=jam.clone() /> });
    let categories_lead = format!(
        "Chaque membre d'une équipe qui rend un jeu gagne {} XP et le badge Jammeur. Les gagnants reçoivent en plus l'XP de leur catégorie et le badge Vainqueur de Jam.",
        jam.participation_xp
    );
    let categories = jam
        .categories
        .iter()
        .map(|c| {
            let end = view! { <RowValue text=format!("+{} XP", c.xp_reward) /> }.into_any();
            view! { <ListRow title=c.name.clone() meta=c.reward.clone().unwrap_or_default() end /> }
        })
        .collect_view();
    let rules = jam.rules.clone().map(|r| view! { <Section title="Règles"><p class="ui-body ui-pre">{r}</p></Section> });
    let submissions_open = phase == "Running";
    let mine = (jam.is_member && (teams_open || my_team.is_some())).then(|| {
        view! {
            <MyTeam jam_id=jam.card.id.clone() team=my_team.clone() max=jam.max_team_size
                teams_open submissions_open on_changed />
        }
    });
    let enrol = (jam.can_organise && teams_open).then(|| view! { <Enrol jam_id=jam.card.id.clone() on_changed /> });
    let team_count = format!("{} équipes", jam.teams.len());
    let teams = if jam.teams.is_empty() {
        view! { <EmptyState icon=IconName::Users title="Aucune équipe pour l'instant" body="Crée la tienne : seul ou à plusieurs." /> }.into_any()
    } else {
        let rows = jam.teams.iter().map(|t| view! { <TeamRow team=t.clone() phase=phase.clone() /> }).collect_view();
        view! { <DenseList label="Équipes">{rows}</DenseList> }.into_any()
    };
    let journey = phase_journey(&phase);

    view! {
        <PageHeader title lead="Une game jam de l'association.">{actions}</PageHeader>
        {move || error.get().map(|message| view! { <ErrorText message /> })}
        <Journey label="Où en est la jam" steps=journey />
        {theme}
        <Facts>
            <Fact label="Début" value=starts />
            <Fact label="Fin des rendus" value=ends />
            <Fact label="Fin du vote" value=voting_ends />
            <Fact label="Jury spécial" value=jury_size />
        </Facts>
        {results}
        {about}
        {support}
        <Section title="Catégories et récompenses" lead=categories_lead>
            <DenseList label="Catégories">{categories}</DenseList>
        </Section>
        {rules}
        {mine}
        {how}
        {vote}
        <Section title="Équipes" meta=team_count>{teams}</Section>
        {jury}
        {enrol}
    }
}

/// The Bureau registers a member who asked for it.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn Enrol(jam_id: String, on_changed: Callback<()>) -> impl IntoView {
    let id = StoredValue::new(jam_id);
    let directory: Directory = Resource::new(|| (), |()| async { get_directory().await });
    let (member, set_member) = signal(String::new());
    let (team, set_team) = signal(String::new());
    let enrol = Action::new(move |(m, t): &(String, String)| {
        let (m, t) = (m.clone(), t.clone());
        async move { enrol_in_jam(id.get_value(), m, t).await }
    });
    view! {
        <Section title="Inscrire un membre" lead="Pour quelqu'un qui te l'a demandé. La personne peut quitter son équipe ensuite.">
            <MemberSuggestions directory />
            {move || enrol.value().get().map(|r| match r {
                Ok(done) => view! {
                    <Notice kind=NoticeKind::Success>{done}</Notice>
                    <Cluster>
                        <Button icon=IconName::Users on:click=move |_| on_changed.run(())>"Actualiser les équipes"</Button>
                    </Cluster>
                }.into_any(),
                Err(e) => view! { <ErrorText message=e.to_string() /> }.into_any(),
            })}
            <Form on:submit=move |ev| { ev.prevent_default(); enrol.dispatch((member.get_untracked(), team.get_untracked())); set_team.set(String::new()); }>
                <Field id="inscrire-membre" label="Membre (pseudo Discord)">
                    <input id="inscrire-membre" class="ui-control" type="text" required=true list=MEMBERS_LIST autocomplete="off"
                        prop:value=move || member.get() on:input=move |ev| set_member.set(event_target_value(&ev)) />
                </Field>
                <Field id="inscrire-equipe" label="Nom d'équipe (optionnel)" hint="Son pseudo par défaut.">
                    <input id="inscrire-equipe" class="ui-control" type="text" maxlength="60" aria-describedby="inscrire-equipe-hint"
                        prop:value=move || team.get() on:input=move |ev| set_team.set(event_target_value(&ev)) />
                </Field>
                <FormActions>
                    <Button kind=ButtonKind::Primary button_type="submit" icon=IconName::Plus disabled=Signal::derive(move || enrol.pending().get())>
                        {move || if enrol.pending().get() { "Inscription…" } else { "Inscrire" }}
                    </Button>
                </FormActions>
            </Form>
        </Section>
    }
}

/// The slides the jam is presented with: the download, and for the Bureau
/// the form that adds, replaces or removes them.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn Support(
    jam_id: String,
    file: Option<String>,
    can_organise: bool,
    before_start: bool,
    on_changed: Callback<()>,
) -> impl IntoView {
    let url = format!("/api/jams/{jam_id}/support");
    let id = StoredValue::new(jam_id);
    let (error, set_error) = signal(Option::<String>::None);
    let (sending, set_sending) = signal(false);
    let remove = Action::new(move |(): &()| async move { delete_jam_support(id.get_value()).await });
    Effect::new(move |_| {
        if let Some(r) = remove.value().get() {
            match r {
                Ok(()) => on_changed.run(()),
                Err(e) => set_error.set(Some(e.to_string())),
            }
        }
    });
    let has_file = file.is_some();
    let submit_to = url.clone();
    let download = file.map(|f| view! {
        <Cluster>
            <ButtonLink href=url external=true icon=IconName::DownloadSimple>{format!("Télécharger : {f}")}</ButtonLink>
            {can_organise.then(|| view! {
                <Button kind=ButtonKind::Ghost icon=IconName::Trash disabled=Signal::derive(move || remove.pending().get())
                    on:click=move |_| { remove.dispatch(()); }>"Retirer le support"</Button>
            })}
        </Cluster>
    });
    let hint = if before_start {
        "PowerPoint, ODP ou PDF. Seul le Bureau le voit avant le début de la jam."
    } else {
        "PowerPoint, ODP ou PDF. Tous les membres peuvent le télécharger."
    };
    let form = can_organise.then(|| view! {
        <Form attr:method="post" attr:action=submit_to attr:enctype="multipart/form-data"
            on:submit=move |_| set_sending.set(true)>
            <Field id="support-fichier" label=if has_file { "Remplacer le support" } else { "Ajouter un support" } wide=true hint=hint>
                <input id="support-fichier" class="ui-control" type="file" name="file" required=true
                    accept=".pptx,.ppt,.odp,.pdf" aria-describedby="support-fichier-hint" />
            </Field>
            <FormActions>
                <Button button_type="submit" icon=IconName::UploadSimple disabled=Signal::derive(move || sending.get())>
                    {move || if sending.get() { "Envoi en cours…" } else { "Envoyer le support" }}
                </Button>
            </FormActions>
        </Form>
    });
    view! {
        <Section title="Support de présentation">
            {move || error.get().map(|message| view! { <ErrorText message /> })}
            {download}
            {form}
        </Section>
    }
}

/// `window`, in the browser only.
fn web_sys_window() -> Option<leptos::web_sys::Window> {
    #[cfg(feature = "hydrate")]
    {
        leptos::web_sys::window()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        None
    }
}

#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn TeamRow(team: JamTeamItem, phase: String) -> impl IntoView {
    let meta = team.members.iter().map(|m| format!("@{m}")).collect::<Vec<_>>().join(", ");
    let end = match &team.entry {
        Some(_) => view! { <Tag kind=TagKind::Accent icon=IconName::CheckCircle>"Jeu rendu"</Tag> }.into_any(),
        None => match phase.as_str() {
            "Registration" => view! { <Tag icon=IconName::Users>"Inscrit"</Tag> }.into_any(),
            "Running" => view! { <Tag icon=IconName::Hourglass>"En création"</Tag> }.into_any(),
            _ => view! { <Tag>"Pas de jeu rendu"</Tag> }.into_any(),
        },
    };
    let entry = team.entry.clone().map(|e| {
        let id = team.id.clone();
        view! {
            <RowText text=format!("{} (rendu le {})", e.title, e.when) />
            {e.description.map(|d| view! { <RowText text=d /> })}
            <Cluster>
                {e.url.map(|u| view! { <ButtonLink href=u new_tab=true icon=IconName::ArrowSquareOut>"Jouer"</ButtonLink> })}
                {e.file.map(|f| view! {
                    <ButtonLink href=format!("/api/jams/entries/{id}/file") external=true icon=IconName::DownloadSimple>{format!("Télécharger : {f}")}</ButtonLink>
                })}
            </Cluster>
        }
    });
    view! { <ListRow title=team.name.clone() meta end>{entry}</ListRow> }
}

#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn MyTeam(
    jam_id: String,
    team: Option<JamTeamItem>,
    max: i16,
    teams_open: bool,
    submissions_open: bool,
    on_changed: Callback<()>,
) -> impl IntoView {
    let id = StoredValue::new(jam_id.clone());
    let (name, set_name) = signal(String::new());
    let (invite, set_invite) = signal(String::new());
    let (error, set_error) = signal(Option::<String>::None);
    let create = Action::new(move |n: &String| {
        let n = n.clone();
        async move { create_jam_team(id.get_value(), n).await }
    });
    let add = Action::new(move |u: &String| {
        let u = u.clone();
        async move { add_jam_member(id.get_value(), u).await }
    });
    let leave = Action::new(move |(): &()| async move { leave_jam_team(id.get_value()).await });
    for action in [create, add] {
        Effect::new(move |_| {
            if let Some(r) = action.value().get() {
                match r {
                    Ok(()) => {
                        set_error.set(None);
                        set_invite.set(String::new());
                        on_changed.run(());
                    }
                    Err(e) => set_error.set(Some(e.to_string())),
                }
            }
        });
    }
    Effect::new(move |_| {
        if let Some(r) = leave.value().get() {
            match r {
                Ok(()) => on_changed.run(()),
                Err(e) => set_error.set(Some(e.to_string())),
            }
        }
    });

    let body = match team {
        None => view! {
            <Form on:submit=move |ev| { ev.prevent_default(); create.dispatch(name.get()); }>
                <Field id="equipe-nom" label="Nom de ton équipe" wide=true hint="Tu pourras ajouter des coéquipiers ensuite, ou faire la jam seul.">
                    <input id="equipe-nom" class="ui-control" type="text" required=true maxlength="60" aria-describedby="equipe-nom-hint"
                        prop:value=move || name.get() on:input=move |ev| set_name.set(event_target_value(&ev)) />
                </Field>
                <FormActions>
                    <Button kind=ButtonKind::Primary button_type="submit" icon=IconName::Plus disabled=Signal::derive(move || create.pending().get())>
                        "Créer mon équipe"
                    </Button>
                </FormActions>
            </Form>
        }.into_any(),
        Some(team) => {
            let full = i16::try_from(team.members.len()).unwrap_or(i16::MAX) >= max;
            let members = team.members.iter().map(|m| format!("@{m}")).collect::<Vec<_>>().join(", ");
            let entry = team.entry.clone();
            let submit_to = format!("/api/jams/{jam_id}/entry");
            view! {
                <p class="ui-body">{format!("{} ({} / {max}) : {members}", team.name, team.members.len())}</p>
                {(teams_open && !full).then(|| view! {
                    <Form on:submit=move |ev| { ev.prevent_default(); add.dispatch(invite.get()); }>
                        <Field id="equipe-ajout" label="Ajouter un coéquipier (pseudo Discord)">
                            <input id="equipe-ajout" class="ui-control" type="text" required=true
                                prop:value=move || invite.get() on:input=move |ev| set_invite.set(event_target_value(&ev)) />
                        </Field>
                        <FormActions>
                            <Button button_type="submit" icon=IconName::Plus disabled=Signal::derive(move || add.pending().get())>"Ajouter"</Button>
                        </FormActions>
                    </Form>
                })}
                {entry.clone().map(|e| view! {
                    <p class="ui-meta">{format!("Jeu rendu : {} (le {}). Un nouvel envoi le remplace.", e.title, e.when)}</p>
                })}
                {submissions_open.then(|| view! {
                    <Panel>
                        <h3 class="ui-h3">{if entry.is_some() { "Remplacer notre jeu" } else { "Rendre notre jeu" }}</h3>
                        // `assets/jam-upload.js` sends the file in pieces and fills in the progress.
                        <Form attr:method="post" attr:action=submit_to attr:enctype="multipart/form-data" attr:data-envoi="1">
                            <Field id="rendu-titre" label="Titre du jeu" wide=true>
                                <input id="rendu-titre" class="ui-control" type="text" name="title" required=true maxlength="120" />
                            </Field>
                            <Field id="rendu-texte" label="Présentation (optionnel)" wide=true>
                                <textarea id="rendu-texte" class="ui-control" name="description" rows="2" maxlength="2000"></textarea>
                            </Field>
                            <Field id="rendu-lien" label="Lien pour jouer (itch.io…)" hint="Un lien, un fichier, ou les deux.">
                                <input id="rendu-lien" class="ui-control" type="url" name="url" placeholder="https://" aria-describedby="rendu-lien-hint" />
                            </Field>
                            <Field id="rendu-fichier" label="Fichier du jeu (500 Mo maximum)">
                                <input id="rendu-fichier" class="ui-control" type="file" name="file" />
                            </Field>
                            <div>
                                <progress data-envoi-barre="1" aria-label="Progression de l'envoi" max="100" value="0" hidden=true style="width:100%"></progress>
                                <p class="ui-meta" data-envoi-etat="1" aria-live="polite"></p>
                            </div>
                            <FormActions>
                                <Button kind=ButtonKind::Primary button_type="submit" icon=IconName::UploadSimple>"Rendre le jeu"</Button>
                            </FormActions>
                        </Form>
                    </Panel>
                })}
                {teams_open.then(|| view! {
                    <Cluster>
                        <Button kind=ButtonKind::Ghost icon=IconName::SignOut disabled=Signal::derive(move || leave.pending().get())
                            on:click=move |_| { leave.dispatch(()); }>"Quitter l'équipe"</Button>
                    </Cluster>
                })}
            }.into_any()
        }
    };
    view! {
        <Section title="Mon équipe">
            {move || error.get().map(|message| view! { <ErrorText message /> })}
            {body}
        </Section>
    }
}

/// How to score, for everybody who does: what each score means, what to look
/// at in each category, and how the two results make the final one.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn HowToScore(categories: Vec<JamCategoryItem>) -> impl IntoView {
    use gamecloud_shared::jams::{guide, SCALE};
    let scale = SCALE
        .iter()
        .map(|(n, name, means)| view! { <ListRow title=format!("{n} / 5, {name}") meta=(*means).to_string() /> })
        .collect_view();
    let judged: Vec<&JamCategoryItem> = categories.iter().filter(|c| c.kind == "Judged").collect();
    let total: i32 = judged.iter().map(|c| i32::from(c.weight)).sum();
    let shares = judged
        .iter()
        .map(|c| {
            let share = if total == 0 { 100 / i32::try_from(judged.len()).unwrap_or(1).max(1) } else { (i32::from(c.weight) * 100 + total / 2) / total };
            format!("{} {share} %", c.name)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let rows = categories
        .iter()
        .map(|c| {
            if c.kind == "Overall" {
                let shares = shares.clone();
                return view! {
                    <ListRow title=c.name.clone() meta="Tu ne le notes pas : il se calcule.">
                        <RowText text=format!("Moyenne des autres notes, selon leur poids : {shares}.") />
                    </ListRow>
                }.into_any();
            }
            let who = if c.kind == "Public" { "Les votes seuls : le jury ne le note pas." } else { "Jury spécial et votes, moitié chacun." };
            let details = guide(&c.name).map(|g| {
                let weigh = g.criteria.iter().map(|(what, share)| format!("{share} % : {what}")).collect::<Vec<_>>();
                view! {
                    <RowText text=g.question />
                    {weigh.into_iter().map(|w| view! { <RowText text=w /> }).collect_view()}
                    <RowText text=g.beware />
                }
            });
            view! { <ListRow title=c.name.clone() meta=who>{details}</ListRow> }.into_any()
        })
        .collect_view();
    view! {
        <Section title="Comment noter" lead="Joue d'abord, note ensuite. Une seule note de 1 à 5 par catégorie : les pourcentages t'aident à la choisir. Juge le jeu, pas la personne, et pense qu'il a été fait en un week-end. Un jeu que tu n'as pas pu lancer ne se note pas.">
            <DenseList label="Ce que veut dire chaque note">{scale}</DenseList>
            <DenseList label="Quoi regarder dans chaque catégorie">{rows}</DenseList>
        </Section>
    }
}

/// Who is scoring: a member through their account, or a special juror
/// through their link.
#[derive(Clone)]
enum Voter {
    Member(String),
    Juror(String),
}

impl Voter {
    async fn score(self, team: String, category: String, score: u8) -> Result<(), ServerFnError> {
        match self {
            Self::Member(jam) => vote_jam(jam, team, category, score).await,
            Self::Juror(token) => jury_vote(token, team, category, score).await,
        }
    }

    fn file(&self, team: &str) -> String {
        match self {
            Self::Member(_) => format!("/api/jams/entries/{team}/file"),
            Self::Juror(token) => format!("/api/jams/jury/{token}/{team}"),
        }
    }
}

/// The games to score, with a score per category. `rated` follows which
/// (game, category) pairs have one.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn Ballot(
    voter: Voter,
    games: Vec<JamTeamItem>,
    categories: Vec<JamCategoryItem>,
    scores: Vec<JamScore>,
    rated: RwSignal<BTreeSet<(String, String)>>,
) -> impl IntoView {
    let rows = games.into_iter().map(|g| {
        let team_id = g.id.clone();
        let title = g.entry.as_ref().map_or_else(|| g.name.clone(), |e| format!("{} ({})", e.title, g.name));
        let selects = categories.iter().map(|c| {
            let current = scores.iter().find(|s| s.team_id == team_id && s.category_id == c.id).map(|s| s.score);
            let (saved, set_saved) = signal(current);
            let (error, set_error) = signal(Option::<String>::None);
            let (tid, cid) = (team_id.clone(), c.id.clone());
            let pair = (team_id.clone(), c.id.clone());
            let voter = voter.clone();
            let cast = Action::new(move |score: &u8| {
                let (voter, tid, cid, score) = (voter.clone(), tid.clone(), cid.clone(), *score);
                async move { voter.score(tid, cid, score).await.map(|()| score) }
            });
            Effect::new(move |_| {
                if let Some(r) = cast.value().get() {
                    match r {
                        Ok(s) => {
                            set_saved.set(Some(s));
                            set_error.set(None);
                            rated.update(|r| { r.insert(pair.clone()); });
                        }
                        Err(e) => set_error.set(Some(e.to_string())),
                    }
                }
            });
            let field_id = format!("note-{}-{}", team_id, c.id);
            view! {
                <Field id=field_id.clone() label=c.name.clone()>
                    <select id=field_id class="ui-control"
                        prop:value=move || saved.get().map(|s| s.to_string()).unwrap_or_default()
                        on:change=move |ev| {
                            if let Ok(s) = event_target_value(&ev).parse::<u8>() { cast.dispatch(s); }
                        }>
                        <option value="">"Pas encore noté"</option>
                        {gamecloud_shared::jams::SCALE.iter().map(|(n, name, _)| view! {
                            <option value=n.to_string() selected={current == Some(*n)}>{format!("{n} / 5, {name}")}</option>
                        }).collect_view()}
                    </select>
                </Field>
                {move || error.get().map(|message| view! { <ErrorText message /> })}
            }
        }).collect_view();
        let play = g.entry.clone().map(|e| {
            let file = voter.file(&g.id);
            view! {
                {e.description.map(|d| view! { <RowText text=d /> })}
                <Cluster>
                    {e.url.map(|u| view! { <ButtonLink href=u new_tab=true icon=IconName::ArrowSquareOut>"Jouer"</ButtonLink> })}
                    {e.file.map(|f| view! { <ButtonLink href=file external=true icon=IconName::DownloadSimple>{format!("Télécharger : {f}")}</ButtonLink> })}
                </Cluster>
            }
        });
        view! {
            <ListRow title>
                {play}
                <div class="ui-form">{selects}</div>
            </ListRow>
        }
    }).collect_view();
    view! { <DenseList label="Jeux à noter">{rows}</DenseList> }
}

fn pairs(scores: &[JamScore]) -> RwSignal<BTreeSet<(String, String)>> {
    RwSignal::new(scores.iter().map(|s| (s.team_id.clone(), s.category_id.clone())).collect())
}

#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn Vote(jam: JamView) -> impl IntoView {
    let games: Vec<JamTeamItem> = jam.teams.iter().filter(|t| t.entry.is_some() && !t.mine).cloned().collect();
    let lead = "Joue, puis donne une note dans chaque catégorie. Elle s'enregistre toute seule, et tu peux la changer jusqu'à la fin du vote.";
    if games.is_empty() {
        return view! {
            <Section title="Vote" lead>
                <EmptyState icon=IconName::GameController title="Aucun jeu à noter" body="Aucune autre équipe n'a rendu de jeu." />
            </Section>
        }.into_any();
    }
    let categories: Vec<JamCategoryItem> = jam.categories.iter().filter(|c| c.kind != "Overall").cloned().collect();
    let needed = games.len().min(gamecloud_shared::jams::MIN_RATED_GAMES);
    let rated = pairs(&jam.my_scores);
    view! {
        <Section title="Vote" lead>
            {move || {
                let done = rated.with(|r| r.iter().map(|(team, _)| team).collect::<BTreeSet<_>>().len());
                if done >= needed {
                    view! { <Notice kind=NoticeKind::Success>"Ton vote compte. Tu peux encore le changer jusqu'à la fin."</Notice> }
                } else {
                    view! { <Notice kind=NoticeKind::Info>{format!("Note au moins {needed} jeux pour que ton vote compte : {done} pour l'instant.")}</Notice> }
                }
            }}
            <Ballot voter=Voter::Member(jam.card.id.clone()) games categories scores=jam.my_scores.clone() rated />
        </Section>
    }.into_any()
}

/// The special jury, for the Bureau: who sits on it, and the links to send.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn SpecialJury(jam_id: String, jurors: Vec<JurorItem>, open: bool, on_changed: Callback<()>) -> impl IntoView {
    let id = StoredValue::new(jam_id);
    let (name, set_name) = signal(String::new());
    let (error, set_error) = signal(Option::<String>::None);
    let invite = Action::new(move |n: &String| {
        let n = n.clone();
        async move { invite_juror(id.get_value(), n).await }
    });
    let remove = Action::new(move |juror: &String| {
        let juror = juror.clone();
        async move { remove_juror(juror).await }
    });
    for action in [invite, remove] {
        Effect::new(move |_| {
            if let Some(r) = action.value().get() {
                match r {
                    Ok(()) => on_changed.run(()),
                    Err(e) => set_error.set(Some(e.to_string())),
                }
            }
        });
    }
    let list = if jurors.is_empty() {
        view! { <EmptyState icon=IconName::SealCheck title="Pas encore de jury" body="Sans jury, les votes décident seuls." /> }.into_any()
    } else {
        let rows = jurors.into_iter().map(|j| {
            let end = match &j.accepted {
                Some(_) => view! { <Tag kind=TagKind::Accent icon=IconName::CheckCircle>"Confirmé"</Tag> }.into_any(),
                None => view! { <Tag icon=IconName::Hourglass>"En attente"</Tag> }.into_any(),
            };
            let meta = j.accepted.as_ref().map_or_else(|| "Envoie ce lien à cette personne seulement.".to_string(), |at| format!("Place confirmée le {at}. {}.", j.progress));
            let field = format!("jury-lien-{}", j.id);
            let juror = j.id.clone();
            view! {
                <ListRow title=j.name.clone() meta end>
                    <Field id=field.clone() label="Lien d'invitation" wide=true>
                        <input id=field class="ui-control" type="text" readonly=true value=j.link onclick="this.select()" />
                    </Field>
                    {open.then(|| view! {
                        <Cluster>
                            <Button kind=ButtonKind::Ghost icon=IconName::Trash disabled=Signal::derive(move || remove.pending().get())
                                on:click=move |_| { remove.dispatch(juror.clone()); }>"Retirer du jury"</Button>
                        </Cluster>
                    })}
                </ListRow>
            }
        }).collect_view();
        view! { <DenseList label="Jury spécial">{rows}</DenseList> }.into_any()
    };
    view! {
        <Section title="Jury spécial" lead="Des personnes invitées, sans compte ni Discord. Chacune reçoit son lien, confirme sa place, puis note les jeux. Le jury compte pour moitié dans chaque catégorie.">
            {move || error.get().map(|message| view! { <ErrorText message /> })}
            {list}
            {open.then(|| view! {
                <Form on:submit=move |ev| { ev.prevent_default(); invite.dispatch(name.get_untracked()); set_name.set(String::new()); }>
                    <Field id="jury-nom" label="Nom de la personne" hint="Un lien privé est créé pour elle. Qui a ce lien peut noter à sa place.">
                        <input id="jury-nom" class="ui-control" type="text" required=true maxlength="80" aria-describedby="jury-nom-hint"
                            prop:value=move || name.get() on:input=move |ev| set_name.set(event_target_value(&ev)) />
                    </Field>
                    <FormActions>
                        <Button kind=ButtonKind::Primary button_type="submit" icon=IconName::Plus disabled=Signal::derive(move || invite.pending().get())>"Créer l'invitation"</Button>
                    </FormActions>
                </Form>
            })}
        </Section>
    }
}

// ---------------------------------------------------------------------------
// /jury/:token
// ---------------------------------------------------------------------------

/// `/jury/:token`: a special juror's page. No account, the link is the key.
#[component]
pub fn JuryPage() -> impl IntoView {
    let params = use_params_map();
    let token = move || params.read().get("token").unwrap_or_default();
    let jury = Resource::new(token, |token| async move { get_jury(token).await });
    let refresh = Callback::new(move |()| jury.refetch());
    view! {
        <Page pattern=Pattern::Detail>
            <Suspense fallback=|| view! { <RowsSkeleton rows=5 /> }>
                {move || jury.get().map(|result| match result {
                    Err(e) => view! {
                        <PageHeader kicker="Jury spécial" title="Invitation introuvable" />
                        <ErrorState message=e.to_string() on_retry=refresh />
                    }.into_any(),
                    Ok(v) => view! { <JuryBody jury=v token=token() on_changed=refresh /> }.into_any(),
                })}
            </Suspense>
        </Page>
    }
}

#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn JuryBody(jury: JuryView, token: String, on_changed: Callback<()>) -> impl IntoView {
    let key = StoredValue::new(token.clone());
    let (error, set_error) = signal(Option::<String>::None);
    let accept = Action::new(move |(): &()| async move { accept_jury(key.get_value()).await });
    Effect::new(move |_| {
        if let Some(r) = accept.value().get() {
            match r {
                Ok(()) => on_changed.run(()),
                Err(e) => set_error.set(Some(e.to_string())),
            }
        }
    });
    let card = jury.card.clone();
    let phase = card.phase.clone();
    let before_vote = matches!(phase.as_str(), "Registration" | "Running");
    let status = if !jury.accepted {
        if matches!(phase.as_str(), "Deliberation" | "Results") {
            view! { <Notice>"Le vote est clos. Merci quand même d'être passé."</Notice> }.into_any()
        } else {
            view! {
                <Notice>{format!("Le Bureau de GameCloud t'invite au jury spécial. Tu joueras aux jeux rendus et tu les noteras de 1 à 5, entre le {} et le {}. Ton avis compte pour moitié dans le résultat.", card.ends, card.voting_ends)}</Notice>
                <Cluster>
                    <Button kind=ButtonKind::Primary icon=IconName::Check disabled=Signal::derive(move || accept.pending().get())
                        on:click=move |_| { accept.dispatch(()); }>"Confirmer ma place dans le jury"</Button>
                </Cluster>
            }.into_any()
        }
    } else if before_vote {
        view! { <Notice kind=NoticeKind::Success>{format!("C'est confirmé : tu es dans le jury. Garde ce lien, il te servira à noter. Le vote ouvre le {} et se termine le {}.", card.ends, card.voting_ends)}</Notice> }.into_any()
    } else if phase == "Voting" {
        view! { <Notice kind=NoticeKind::Success>{format!("Ta place dans le jury est confirmée. Tu peux noter jusqu'au {}. Garde ce lien pour revenir.", card.voting_ends)}</Notice> }.into_any()
    } else {
        view! { <Notice kind=NoticeKind::Success>"Le vote est clos. Merci pour ton temps et tes notes !"</Notice> }.into_any()
    };
    let judged: Vec<JamCategoryItem> = jury.categories.iter().filter(|c| c.kind == "Judged").cloned().collect();
    let ballot = (jury.accepted && phase == "Voting").then(|| {
        if jury.games.is_empty() {
            return view! { <EmptyState icon=IconName::GameController title="Aucun jeu à noter" body="Aucune équipe n'a rendu de jeu." /> }.into_any();
        }
        let expected = jury.games.len() * judged.len();
        let rated = pairs(&jury.scores);
        view! {
            <Section title="Tes notes" lead="Elles s'enregistrent toutes seules, et tu peux les changer jusqu'à la fin du vote.">
                {move || {
                    let done = rated.with(BTreeSet::len);
                    if done >= expected {
                        view! { <Notice kind=NoticeKind::Success>"Tous les jeux sont notés, tes notes sont bien enregistrées. Merci !"</Notice> }
                    } else {
                        view! { <Notice kind=NoticeKind::Info>{format!("{done} notes enregistrées sur {expected}.")}</Notice> }
                    }
                }}
                <Ballot voter=Voter::Juror(token.clone()) games=jury.games.clone() categories=judged.clone() scores=jury.scores.clone() rated />
            </Section>
        }.into_any()
    });
    let theme = card.theme.clone().map(|t| view! { <Facts><Fact label="Thème" value=t /></Facts> });
    let about = jury.description.clone().map(|d| view! { <Section title="À propos"><p class="ui-body ui-pre">{d}</p></Section> });
    let results = (!jury.results.is_empty()).then(|| view! { <Results results=jury.results.clone() /> });
    view! {
        <PageHeader kicker="Jury spécial" title=card.title.clone() lead=format!("Bonjour {}.", jury.name) />
        {move || error.get().map(|message| view! { <ErrorText message /> })}
        {status}
        {theme}
        {results}
        <HowToScore categories=jury.categories.clone() />
        {ballot}
        {about}
    }
}

#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn Results(results: Vec<JamResult>) -> impl IntoView {
    view! {
        <Section title="Résultats" lead="Deux résultats par catégorie, celui du jury spécial et celui des votes. Leur moyenne donne la note finale.">
            <DenseList label="Gagnants">
                {results.into_iter().map(|r| {
                    let end = match &r.team {
                        Some(_) => view! { <Tag kind=TagKind::Accent icon=IconName::Trophy>{r.score.clone().unwrap_or_default()}</Tag> }.into_any(),
                        None => view! { <Tag>"Aucun vote"</Tag> }.into_any(),
                    };
                    let meta = r.team.clone().map_or_else(
                        || "Personne n'a voté dans cette catégorie.".to_string(),
                        |t| format!("{t} : {}", r.members.iter().map(|m| format!("@{m}")).collect::<Vec<_>>().join(", ")),
                    );
                    let reward = r.reward.clone().map(|x| format!("{x}, ")).unwrap_or_default();
                    view! {
                        <ListRow title=r.category.clone() meta end>
                            <RowText text=format!("Récompense : {reward}+{} XP", r.xp_reward) />
                            {r.ranking.iter().enumerate().map(|(i, line)| view! { <RowText text=format!("{}. {line}", i + 1) /> }).collect_view()}
                        </ListRow>
                    }
                }).collect_view()}
            </DenseList>
        </Section>
    }
}
