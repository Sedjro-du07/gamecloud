//! Top-level Leptos `App` component and document `<head>` shell.

use leptos::prelude::*;
use leptos_meta::{provide_meta_context, Link, Meta, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Redirect, Route, Router, Routes},
    ParamSegment, StaticSegment,
};

use crate::{
    components::{
        app_shell::AppShell,
        ui::{ButtonKind, ButtonLink, EmptyState, IconName, Page, PageHeader, Pattern, Quote},
    },
    pages::{
        admin::AdminPage,
        calendar::CalendarPage,
        design::DesignPage,
        home::HomePage,
        kumo::KumoPage,
        new_project::NewProjectPage,
        leaderboard::LeaderboardPage,
        profile::ProfilePage,
        project_detail::ProjectDetailPage,
        projects::ProjectsPage,
        quests::QuestsPage,
        resources::ResourcesPage,
        reviews::ReviewsPage,
        scan::ScanPage,
        shares::SharesPage,
        tests::{ApplicationPage, PreRegistrationPage, TestsPage},
        involvement::{SheetPage, SheetPrintPage},
        jams::{JamPage, JamsPage, JuryPage},
        track_detail::TrackDetailPage,
        tracks::TrackPickerPage,
    },
};

/// Document `<head>` shared by SSR + CSR. `cargo-leptos` injects
/// `pkg/gamecloud.css` and `pkg/gamecloud.js` automatically; the
/// `HydrationScripts` component renders the `<script>` tag that boots
/// the WASM bundle.
#[component]
pub fn Shell(
    /// Leptos options injected by `leptos_axum`. Carries the output
    /// name and the path of the WASM bundle.
    options: leptos::config::LeptosOptions,
) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="fr">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <HydrationScripts options />
                <script src="/jam-upload.js?v=1" defer=true></script>
                <MetaTags />
            </head>
            <body>
                <App />
            </body>
        </html>
    }
}

/// An address that leads nowhere.
#[component]
fn NotFound() -> impl IntoView {
    view! {
        <Page pattern=Pattern::Detail>
            <PageHeader kicker="Erreur 404" title="Zone non cartographiée" lead="Cette adresse ne mène nulle part : le niveau n'existe pas, ou il a été déplacé." />
            <EmptyState icon=IconName::Compass title="Retour au point de sauvegarde">
                <ButtonLink kind=ButtonKind::Primary href="/" icon=IconName::House>"Retour à l'accueil"</ButtonLink>
            </EmptyState>
            <Quote salt=7 />
        </Page>
    }
}

/// Application root. Provides meta context and declares the route table.
#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <Stylesheet id="leptos" href="/pkg/gamecloud.css" />
        // Inter for text, Orbitron for the wordmark and headings.
        <Link rel="preconnect" href="https://fonts.googleapis.com" />
        <Link rel="preconnect" href="https://fonts.gstatic.com" />
        <Link
            rel="stylesheet"
            href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=Orbitron:wght@500;600;700&display=swap"
        />
        // Without this the browser asks for /favicon.ico on every page
        // and gets a 404 each time — harmless, but it fills the console
        // and hides the errors that matter.
        <Link rel="icon" type_="image/png" href="/favicon.png" />
        <Link rel="apple-touch-icon" href="/images/gamecloud-icone-192.png" />
        <Title text="GameCloud OS" />
        <Meta name="description"
              content="GameCloud OS — l'OS gamifié de l'association game-dev d'Epitech Bénin." />

        <Router>
            <AppShell>
                <Routes fallback=|| view! { <NotFound /> }>
                    <Route path=StaticSegment("") view=HomePage />
                    <Route path=StaticSegment("profile") view=ProfilePage />
                    <Route path=StaticSegment("projects") view=ProjectsPage />
                    // Declared *before* the `:id` route below. The
                    // router takes the first match, so with the
                    // parameter first `/projects/new` resolved to the
                    // detail page for a project called "new" and every
                    // member who clicked "Nouveau projet" landed on
                    // "Projet introuvable".
                    <Route path=(StaticSegment("projects"), StaticSegment("new"))
                           view=NewProjectPage />
                    <Route path=(StaticSegment("projects"), ParamSegment("id"))
                           view=ProjectDetailPage />
                    <Route path=StaticSegment("leaderboard") view=LeaderboardPage />
                    <Route path=StaticSegment("quests") view=QuestsPage />
                    <Route path=StaticSegment("resources") view=ResourcesPage />
                    <Route path=StaticSegment("shares") view=SharesPage />
                    <Route path=StaticSegment("tests") view=TestsPage />
                    <Route path=(StaticSegment("tests"), ParamSegment("id"), StaticSegment("preinscription"))
                        view=PreRegistrationPage />
                    <Route path=(StaticSegment("candidature"), ParamSegment("token")) view=ApplicationPage />
                    <Route path=StaticSegment("fiche") view=SheetPage />
                    <Route path=StaticSegment("jams") view=JamsPage />
                    <Route path=(StaticSegment("jams"), ParamSegment("id")) view=JamPage />
                    <Route path=(StaticSegment("jury"), ParamSegment("token")) view=JuryPage />
                    <Route path=(StaticSegment("fiche"), StaticSegment("imprimer")) view=SheetPrintPage />
                    <Route path=StaticSegment("kumo") view=KumoPage />
                    // Preview of the redesign's tokens and primitives; not in the menu.
                    <Route path=StaticSegment("design") view=DesignPage />
                    <Route path=StaticSegment("reviews") view=ReviewsPage />
                    <Route path=StaticSegment("admin") view=AdminPage />
                    <Route path=StaticSegment("scan") view=ScanPage />
                    <Route path=StaticSegment("calendar") view=CalendarPage />
                    // The picker lives under /onboarding; this is the
                    // board for a track you already belong to, which is
                    // a different page for a different moment.
                    <Route path=StaticSegment("tracks") view=TrackPickerPage />
                    <Route path=(StaticSegment("tracks"), ParamSegment("id"))
                           view=TrackDetailPage />
                    // There is no email step any more: signing in with
                    // Discord is the whole of it. These two addresses are
                    // kept only so an old link or bookmark lands on the
                    // profile instead of a 404.
                    <Route path=(StaticSegment("onboarding"), StaticSegment("email"))
                           view=|| view! { <Redirect path="/profile" /> } />
                    <Route path=(StaticSegment("onboarding"), StaticSegment("verify"))
                           view=|| view! { <Redirect path="/profile" /> } />
                    <Route path=(StaticSegment("onboarding"), StaticSegment("tracks"))
                           view=TrackPickerPage />
                </Routes>
            </AppShell>
        </Router>
    }
}
