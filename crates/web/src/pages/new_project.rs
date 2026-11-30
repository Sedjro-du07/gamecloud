//! Project creation — a detail page.
//!
//! A project belongs to one or several tracks, or to the whole
//! association. Track Leads and co-Leads create projects for their own
//! tracks; the President, the Vice-President and the Secretary for any
//! track, or for everybody. The form only offers what the caller may do.
//!
//! Creating a project also creates its GitHub repository — private, in the
//! association's organisation, with push access for every member it
//! concerns who has linked a GitHub account.

use leptos::prelude::*;
use leptos_router::{hooks::use_navigate, NavigateOptions};

use crate::{
    api::ProjectCreationRights,
    components::ui::{
        vocab::track_name, Button, ButtonKind, ButtonLink, EmptyState, ErrorText, Field, Form,
        FormActions, FormRow, IconName, Notice, Page, PageHeader, PageSkeleton, Pattern,
    },
    server_fns::{create_project, get_project_creation_rights},
};

/// What the form sends.
type Draft = (String, String, String, String, bool, String);

/// The form, for a member allowed to create at least one project.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos prop convention
fn ProjectForm(
    /// What the caller may create.
    rights: ProjectCreationRights,
) -> impl IntoView {
    let allowed = StoredValue::new(rights.tracks.clone());
    let (name, set_name) = signal(String::new());
    let (summary, set_summary) = signal(String::new());
    let (track, set_track) = signal(rights.tracks.first().cloned().unwrap_or_default());
    let (others, set_others) = signal(Vec::<String>::new());
    let (open, set_open) = signal(false);
    let (level, set_level) = signal(String::new());
    let (error, set_error) = signal(Option::<String>::None);
    let navigate = use_navigate();

    let create = Action::new(move |(n, s, t, o, all, l): &Draft| {
        let (n, s, t, o, all, l) = (n.clone(), s.clone(), t.clone(), o.clone(), *all, l.clone());
        async move { create_project(n, s, t, o, all, l).await }
    });
    Effect::new(move |_| {
        if let Some(result) = create.value().get() {
            match result {
                Ok(id) => navigate(&format!("/projects/{id}"), NavigateOptions::default()),
                Err(e) => set_error.set(Some(
                    e.to_string()
                        .split_once("server function: ")
                        .map_or_else(|| e.to_string(), |(_, m)| m.to_string()),
                )),
            }
        }
    });
    let toggle = move |t: String, on: bool| {
        set_others.update(|list| {
            list.retain(|x| x != &t);
            if on {
                list.push(t);
            }
        });
    };

    view! {
        {(!rights.has_github).then(|| view! {
            <Notice>
                "Lie ton compte GitHub sur ton profil avant de commencer : sans ça, tu ne seras pas ajouté au dépôt et tes commits ne rapporteront pas d'XP."
            </Notice>
        })}
        <Form on:submit=move |ev| {
            ev.prevent_default();
            if name.get().trim().is_empty() {
                set_error.set(Some("Le nom est obligatoire.".into()));
                return;
            }
            let primary = track.get();
            let extra: Vec<String> = others.get().into_iter().filter(|t| *t != primary).collect();
            create.dispatch((name.get(), summary.get(), primary, extra.join(","), open.get(), level.get()));
        }>
            <Field id="projet-nom" label="Nom du projet">
                <input id="projet-nom" class="ui-control" type="text" required=true placeholder="Aevaryn"
                    prop:value=move || name.get() on:input=move |ev| set_name.set(event_target_value(&ev)) />
            </Field>
            <Field id="projet-resume" label="En une phrase">
                <input id="projet-resume" class="ui-control" type="text" placeholder="Un RPG narratif en pixel art"
                    prop:value=move || summary.get() on:input=move |ev| set_summary.set(event_target_value(&ev)) />
            </Field>
            <Field id="projet-track" label="Track principale">
                <select id="projet-track" class="ui-control" prop:value=move || track.get()
                    on:change=move |ev| set_track.set(event_target_value(&ev))>
                    {allowed.get_value()
                        .into_iter()
                        .map(|id| { let label = track_name(&id); view! { <option value=id>{label}</option> } })
                        .collect_view()}
                </select>
            </Field>
            {move || {
                let primary = track.get();
                let rest: Vec<String> = allowed.get_value().into_iter().filter(|t| *t != primary).collect();
                (!rest.is_empty() && !open.get()).then(|| view! {
                    <FormRow>
                        <div>
                            <p class="ui-meta">"Autres tracks concernées (optionnel)"</p>
                            <ul class="ui-checklist" aria-label="Autres tracks">
                                {rest.into_iter().map(|t| {
                                    let key = StoredValue::new(t.clone());
                                    view! {
                                        <li><label class="ui-checklist__item">
                                            <input type="checkbox"
                                                prop:checked=move || others.get().contains(&key.get_value())
                                                on:change=move |ev| toggle(key.get_value(), event_target_checked(&ev)) />
                                            <span class="ui-checklist__name">{track_name(&t)}</span>
                                        </label></li>
                                    }
                                }).collect_view()}
                            </ul>
                        </div>
                    </FormRow>
                })
            }}
            {rights.open_to_all.then(|| view! {
                <FormRow>
                    <label class="ui-checklist__item">
                        <input type="checkbox" prop:checked=move || open.get()
                            on:change=move |ev| set_open.set(event_target_checked(&ev)) />
                        <span class="ui-checklist__name">"Ouvert à tout le monde"
                            <span class="ui-checklist__sub">"Tous les membres ont accès au dépôt, quelles que soient leurs tracks."</span>
                        </span>
                    </label>
                </FormRow>
            })}
            <Field id="projet-niveau" label="Niveau Epitech (optionnel)">
                <select id="projet-niveau" class="ui-control" on:change=move |ev| set_level.set(event_target_value(&ev))>
                    <option value="">"Aucun"</option>
                    <option value="Tek1">"Tek1"</option>
                    <option value="Tek2">"Tek2"</option>
                    <option value="Tek3">"Tek3"</option>
                    <option value="Master">"Master"</option>
                </select>
            </Field>
            <FormRow>
                <p class="ui-meta">
                    {move || if open.get() {
                        "Le dépôt GitHub sera ouvert à tous les membres qui ont lié leur compte GitHub.".to_string()
                    } else {
                        let mut names = vec![track_name(&track.get())];
                        names.extend(others.get().iter().filter(|t| **t != track.get()).map(|t| track_name(t)));
                        format!("Le dépôt GitHub sera ouvert aux membres de : {}.", names.join(", "))
                    }}
                </p>
            </FormRow>
            {move || error.get().map(|message| view! { <FormRow><ErrorText message /></FormRow> })}
            <FormActions>
                <Button kind=ButtonKind::Primary button_type="submit" icon=IconName::Plus
                    disabled=Signal::derive(move || create.pending().get())>
                    {move || if create.pending().get() { "Création…" } else { "Créer le projet" }}
                </Button>
            </FormActions>
        </Form>
    }
}

/// Project creation page.
#[component]
pub fn NewProjectPage() -> impl IntoView {
    let rights = Resource::new(|| (), |()| async { get_project_creation_rights().await });
    view! {
        <Page pattern=Pattern::Detail>
            <PageHeader
                title="Nouveau projet"
                lead="Le projet démarre en brouillon. Un dépôt GitHub privé est créé dans l'organisation de l'association ; il devient public le jour où le projet est publié."
            />
            <Suspense fallback=|| view! { <PageSkeleton /> }>
                {move || rights.get().map(|result| match result {
                    Ok(r) if !r.tracks.is_empty() => view! { <ProjectForm rights=r /> }.into_any(),
                    Ok(_) => view! {
                        <EmptyState icon=IconName::Compass
                            title="Création réservée"
                            body="Les projets sont créés par les responsables et co-responsables de track, pour leur track, et par le Président, le Vice-Président et le Secrétaire pour toutes. Parles-en au responsable de ta track." />
                        <ButtonLink kind=ButtonKind::Ghost href="/projects">"Retour aux projets"</ButtonLink>
                    }.into_any(),
                    Err(e) => view! { <ErrorText message=e.to_string() /> }.into_any(),
                })}
            </Suspense>
        </Page>
    }
}
