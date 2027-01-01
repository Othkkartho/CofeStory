use cofestory_core::{
    Bean, CuppingNote, DbSnapshotCounts, EquipmentItem, HealthStatus, NoteFilter, Recipe, Roastery,
    UserPreferences,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::{ApiClient, read_default_score_system};
use crate::components::ai_assistant::AiAssistantView;
use crate::components::brew_timer::BrewTimerView;
use crate::components::coffee_varieties::CoffeeVarietiesView;
use crate::components::cupping_notes::{BrewDraftPrefill, CuppingNotesView};
use crate::components::flavor_wheel::FlavorWheelView;
use crate::components::home::HomeView;
use crate::components::inventory::{BeansView, EquipmentView};
use crate::components::manual_modal::ManualModal;
use crate::components::recipes::RecipesView;
use crate::components::settings::SettingsView;
use crate::components::tutorial::TutorialModal;

const APP_VERSION_LABEL: &str = "v0.4.4";

/// Widest viewport that uses the mobile layout; keep in sync with `style/main.css`.
#[cfg(target_arch = "wasm32")]
const MOBILE_MAX_WIDTH_PX: f64 = 820.0;

/// How often the DB revision is polled in case SSE is buffered, dropped, or unavailable.
#[cfg(target_arch = "wasm32")]
const REVISION_POLL_MS: u32 = 3000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Recipes,
    Timer,
    Notes,
    Equipment,
    Beans,
    FlavorWheel,
    Varieties,
    AiAssistant,
    Settings,
}

impl Tab {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "홈",
            Self::Recipes => "레시피",
            Self::Timer => "타이머",
            Self::Notes => "브루잉 노트",
            Self::Equipment => "기물 관리",
            Self::Beans => "원두 관리",
            Self::FlavorWheel => "플레이버 휠",
            Self::Varieties => "커피 품종",
            Self::AiAssistant => "AI 어시스턴트",
            Self::Settings => "설정",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Home => "⌂",
            Self::Recipes => "▤",
            Self::Timer => "◷",
            Self::Notes => "✎",
            Self::Equipment => "⚙",
            Self::Beans => "☕",
            Self::FlavorWheel => "◔",
            Self::Varieties => "❖",
            Self::AiAssistant => "✦",
            Self::Settings => "☰",
        }
    }

    const fn is_brewing(self) -> bool {
        matches!(self, Self::Recipes | Self::Timer | Self::Notes)
    }

    const fn is_manage(self) -> bool {
        matches!(self, Self::Equipment | Self::Beans)
    }

    const fn is_util(self) -> bool {
        matches!(
            self,
            Self::FlavorWheel | Self::Varieties | Self::AiAssistant
        )
    }

    const fn section(self) -> NavSection {
        match self {
            Self::Home => NavSection::Home,
            Self::Recipes | Self::Timer | Self::Notes => NavSection::Brewing,
            Self::Beans | Self::Equipment => NavSection::Manage,
            Self::FlavorWheel | Self::Varieties | Self::AiAssistant => NavSection::Util,
            Self::Settings => NavSection::Settings,
        }
    }
}

/// Top-level groups shown in the fixed mobile bottom bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Home,
    Brewing,
    Manage,
    Util,
    Settings,
}

impl NavSection {
    /// `data-tour` value the tutorial uses to find the section's bottom-nav button.
    const fn mobile_tour_anchor(self) -> Option<&'static str> {
        match self {
            Self::Home => None,
            Self::Brewing => Some("mobile-nav-brewing"),
            Self::Manage => Some("mobile-nav-manage"),
            Self::Util => Some("mobile-nav-util"),
            Self::Settings => Some("mobile-nav-settings"),
        }
    }

    const fn all() -> [Self; 5] {
        [
            Self::Home,
            Self::Brewing,
            Self::Manage,
            Self::Util,
            Self::Settings,
        ]
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Home => "홈",
            Self::Brewing => "브루잉",
            Self::Manage => "관리",
            Self::Util => "유틸",
            Self::Settings => "설정",
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::Home => "⌂",
            Self::Brewing => "▤",
            Self::Manage => "☕",
            Self::Util => "◔",
            Self::Settings => "☰",
        }
    }

    /// Screens in this section; the first one is where the bottom bar lands.
    const fn tabs(self) -> &'static [Tab] {
        match self {
            Self::Home => &[Tab::Home],
            Self::Brewing => &[Tab::Recipes, Tab::Timer, Tab::Notes],
            Self::Manage => &[Tab::Beans, Tab::Equipment],
            Self::Util => &[Tab::FlavorWheel, Tab::Varieties, Tab::AiAssistant],
            Self::Settings => &[Tab::Settings],
        }
    }
}

/// Mobile viewports land on the home dashboard; desktop opens the recipe list.
fn initial_tab() -> Tab {
    #[cfg(target_arch = "wasm32")]
    {
        let is_mobile = web_sys::window()
            .and_then(|w| w.inner_width().ok())
            .and_then(|v| v.as_f64())
            .is_some_and(|w| w <= MOBILE_MAX_WIDTH_PX);
        if is_mobile {
            return Tab::Home;
        }
    }
    Tab::Recipes
}

/// Stores a fetched value, notifying subscribers only when it changed so that background
/// refreshes do not re-render untouched lists. Returns whether the fetch succeeded.
fn store_fetched<T>(
    target: RwSignal<T>,
    result: Result<T, String>,
    on_error: Option<Callback<(String, bool)>>,
) -> bool
where
    T: PartialEq + Send + Sync + 'static,
{
    match result {
        Ok(value) => {
            if target.with_untracked(|current| *current != value) {
                target.set(value);
            }
            true
        }
        Err(err) => {
            if let Some(notify) = on_error {
                notify.run((err, true));
            }
            false
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn is_page_visible() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .is_some_and(|d| d.visibility_state() == web_sys::VisibilityState::Visible)
}

#[component]
pub fn App() -> impl IntoView {
    let active_tab = RwSignal::new(initial_tab());
    let brewing_expanded = RwSignal::new(true);
    let manage_expanded = RwSignal::new(true);
    let util_expanded = RwSignal::new(true);
    let api = RwSignal::new(ApiClient::from_stored_config());
    let default_score_system = RwSignal::new(read_default_score_system());
    let recipes = RwSignal::new(Vec::<Recipe>::new());
    let notes = RwSignal::new(Vec::<CuppingNote>::new());
    let equipment = RwSignal::new(Vec::<EquipmentItem>::new());
    let beans = RwSignal::new(Vec::<Bean>::new());
    let roasteries = RwSignal::new(Vec::<Roastery>::new());
    let user_prefs = RwSignal::new(UserPreferences::default());
    let prefs_loaded = RwSignal::new(false);
    let health = RwSignal::new(Option::<HealthStatus>::None);
    let selected_timer_recipe = RwSignal::new(Option::<Uuid>::None);
    let note_prefill = RwSignal::new(Option::<BrewDraftPrefill>::None);
    let last_seen_revision = RwSignal::new(0u64);
    let reload_seq = RwSignal::new(0u64);
    let reload_busy = RwSignal::new(false);
    let tutorial_open = RwSignal::new(false);
    let tutorial_auto_checked = RwSignal::new(false);
    let manual_open = RwSignal::new(false);

    let recipes_count = Signal::derive(move || recipes.with(Vec::len));
    let notes_count = Signal::derive(move || notes.with(Vec::len));
    let equipment_count = Signal::derive(move || equipment.with(Vec::len));
    let active_beans_count =
        Signal::derive(move || beans.with(|list| list.iter().filter(|b| !b.is_archived).count()));
    let db_counts = Signal::derive(move || DbSnapshotCounts {
        recipes: recipes.get().len(),
        cupping_notes: notes.get().len(),
        equipment: equipment.get().len(),
        beans: beans.get().len(),
        roasteries: roasteries.get().len(),
        tombstones: 0,
    });

    let status = RwSignal::new(Option::<(String, bool)>::None);
    let status_seq = RwSignal::new(0u64);
    let toast_paused = RwSignal::new(false);

    let clear_notify = Callback::new(move |()| {
        status_seq.update(|s| *s = s.wrapping_add(1));
        toast_paused.set(false);
        status.set(None);
    });

    let on_notify = Callback::new(move |(msg, is_error): (String, bool)| {
        let mut next_seq = 0u64;
        status_seq.update(|s| {
            *s = s.wrapping_add(1);
            next_seq = *s;
        });
        toast_paused.set(false);
        status.set(Some((msg, is_error)));

        #[cfg(target_arch = "wasm32")]
        {
            let duration_ms = if is_error { 6000 } else { 4000 };
            leptos::task::spawn_local(async move {
                gloo_timers::future::TimeoutFuture::new(duration_ms).await;
                while toast_paused.get_untracked() && status_seq.get_untracked() == next_seq {
                    gloo_timers::future::TimeoutFuture::new(250).await;
                }
                if status_seq.get_untracked() == next_seq {
                    status.set(None);
                }
            });
        }
    });

    // Starting a reload supersedes any reload still in flight, so stale responses never win.
    let start_reload = move |on_error: Option<Callback<(String, bool)>>| {
        let client = api.get_untracked();
        let seq = reload_seq.get_untracked().wrapping_add(1);
        reload_seq.set(seq);
        reload_busy.set(true);
        leptos::task::spawn_local(async move {
            let superseded = move || reload_seq.get_untracked() != seq;

            // Read the revision first: a write landing mid-reload then still looks newer.
            let revision = client.get_db_revision().await.ok();

            let fetched = client.health().await.ok();
            if superseded() {
                return;
            }
            // A background refresh keeps the last known status on transient errors.
            if fetched.is_some() || on_error.is_some() {
                store_fetched(health, Ok(fetched), None);
            }

            let fetched = client.list_recipes().await;
            if superseded() {
                return;
            }
            if let Ok(list) = &fetched
                && selected_timer_recipe.get_untracked().is_none()
                && let Some(first) = list.first()
            {
                selected_timer_recipe.set(Some(first.id));
            }
            let mut complete = store_fetched(recipes, fetched, on_error);

            let fetched = client.list_notes(&NoteFilter::default()).await;
            if superseded() {
                return;
            }
            complete &= store_fetched(notes, fetched, on_error);

            let fetched = client.list_equipment(None).await;
            if superseded() {
                return;
            }
            complete &= store_fetched(equipment, fetched, on_error);

            let fetched = client.list_beans().await;
            if superseded() {
                return;
            }
            complete &= store_fetched(beans, fetched, on_error);

            let fetched = client.list_roasteries().await;
            if superseded() {
                return;
            }
            complete &= store_fetched(roasteries, fetched, on_error);

            let fetched = client.get_user_preferences().await;
            if superseded() {
                return;
            }
            if store_fetched(user_prefs, fetched, None) {
                prefs_loaded.set(true);
            } else {
                complete = false;
            }

            // After a partial failure keep the old revision so the next check retries.
            if complete && let Some(rev) = revision {
                last_seen_revision.set(rev);
            }
            reload_busy.set(false);
        });
    };

    let reload_all = Callback::new(move |()| start_reload(Some(on_notify)));
    let reload_all_silent = Callback::new(move |()| start_reload(None));

    // A revision seen while a reload is running is picked up again by the next poll.
    let refresh_if_newer = move |rev: u64| {
        if rev > last_seen_revision.get_untracked() && !reload_busy.get_untracked() {
            reload_all_silent.run(());
        }
    };

    let check_revision = move || async move {
        let client = api.get_untracked();
        if let Ok(rev) = client.get_db_revision().await
            && api.with_untracked(|current| current.mode() == client.mode())
        {
            refresh_if_newer(rev);
        }
    };
    let check_revision_and_refresh = move || leptos::task::spawn_local(check_revision());

    let switch_tab = move |tab: Tab| {
        if active_tab.get_untracked() != tab {
            clear_notify.run(());
            if tab.is_brewing() {
                brewing_expanded.set(true);
            }
            if tab.is_manage() {
                manage_expanded.set(true);
            }
            if tab.is_util() {
                util_expanded.set(true);
            }
            active_tab.set(tab);
        }
        check_revision_and_refresh();
    };

    Effect::new(move |_| {
        reload_all.run(());
    });

    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen::closure::Closure;

        // Push updates over SSE, reconnecting whenever the API target changes.
        type RevisionStream = (
            web_sys::EventSource,
            Closure<dyn FnMut(web_sys::MessageEvent)>,
        );
        Effect::new(move |previous: Option<Option<RevisionStream>>| {
            if let Some(stream) = previous {
                // Revisions from different servers are not comparable.
                last_seen_revision.set(0);
                if let Some((source, _handler)) = stream {
                    source.close();
                }
            }
            let url = api.with(ApiClient::events_url)?;
            let source = web_sys::EventSource::new(&url).ok()?;
            let handler = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
                move |ev: web_sys::MessageEvent| {
                    if let Some(rev) = ev.data().as_string().and_then(|s| s.trim().parse().ok()) {
                        refresh_if_newer(rev);
                    }
                },
            );
            source
                .add_event_listener_with_callback("revision", handler.as_ref().unchecked_ref())
                .ok()?;
            Some((source, handler))
        });

        // Hidden pages skip polling; the visibility listener catches them up.
        leptos::task::spawn_local(async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(REVISION_POLL_MS).await;
                if is_page_visible() {
                    check_revision().await;
                }
            }
        });

        if let Some(document) = web_sys::window().and_then(|w| w.document()) {
            let on_visibility = Closure::<dyn FnMut()>::new(move || {
                if is_page_visible() {
                    check_revision_and_refresh();
                }
            });
            let _ = document.add_event_listener_with_callback(
                "visibilitychange",
                on_visibility.as_ref().unchecked_ref(),
            );
            // `App` lives as long as the page, so the listener is never removed.
            on_visibility.forget();
        }
    }

    Effect::new(move |_| {
        if prefs_loaded.get() && !tutorial_auto_checked.get_untracked() {
            tutorial_auto_checked.set(true);
            if !user_prefs.get_untracked().tutorial_completed {
                tutorial_open.set(true);
            }
        }
    });

    let on_finish_tutorial = Callback::new(move |()| {
        tutorial_open.set(false);
        // Before preferences load, saving would overwrite the stored ones with defaults.
        if !prefs_loaded.get_untracked() {
            return;
        }
        let mut next = user_prefs.get_untracked();
        if next.tutorial_completed {
            return;
        }
        next.tutorial_completed = true;
        user_prefs.set(next.clone());
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            match client.save_user_preferences(&next).await {
                Ok(saved) => {
                    user_prefs.set(saved);
                    check_revision().await;
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    });

    let active_section = Memo::new(move |_| active_tab.get().section());

    let on_open_manual = Callback::new(move |()| manual_open.set(true));
    let on_replay_tutorial = Callback::new(move |()| {
        manual_open.set(false);
        tutorial_open.set(true);
    });

    let on_start_brew = Callback::new(move |recipe_id: Uuid| {
        selected_timer_recipe.set(Some(recipe_id));
        switch_tab(Tab::Timer);
    });

    let on_create_note_from_brew =
        Callback::new(move |(recipe_id, total_time_sec): (Uuid, u32)| {
            note_prefill.set(Some(BrewDraftPrefill {
                recipe_id,
                total_time_sec,
            }));
            switch_tab(Tab::Notes);
        });

    let chevron = move |open_sig: RwSignal<bool>| {
        view! {
            <svg
                class=move || if open_sig.get() { "combobox-chevron open" } else { "combobox-chevron" }
                viewBox="0 0 16 16"
                width="14"
                height="14"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
            >
                <polyline points="4 6 8 10 12 6"></polyline>
            </svg>
        }
    };

    view! {
        <div class="app-shell">
            <aside class="sidebar" aria-label="주 메뉴">
                <div class="brand-mark">
                    <div class="brand-icon-wrap" aria-hidden="true">
                        <img class="brand-icon brand-icon-light" src="/assets/icon-light.png" alt="" width="44" height="44" />
                        <img class="brand-icon brand-icon-dark" src="/assets/icon-dark.png" alt="" width="44" height="44" />
                    </div>
                    <div>
                        <p class="brand-title">"CofeStory"</p>
                        <p class="brand-sub">"Pour-over & Cupping"</p>
                    </div>
                </div>

                <nav aria-label="페이지 이동">
                    <ul class="nav-list">
                        <li>
                            <button
                                type="button"
                                class=move || if active_tab.get() == Tab::Home { "nav-btn active" } else { "nav-btn" }
                                aria-current=move || if active_tab.get() == Tab::Home { Some("page") } else { None }
                                on:click=move |_| switch_tab(Tab::Home)
                            >
                                <span aria-hidden="true">{Tab::Home.icon()}</span>
                                <span>{Tab::Home.label()}</span>
                            </button>
                        </li>

                        <li class="nav-group">
                            <button
                                type="button"
                                class=move || if active_tab.get().is_brewing() { "nav-btn nav-parent-btn has-active" } else { "nav-btn nav-parent-btn" }
                                aria-expanded=move || if brewing_expanded.get() { "true" } else { "false" }
                                aria-controls="nav-group-brewing"
                                data-tour="nav-brewing"
                                on:click=move |_| {
                                    brewing_expanded.update(|open| *open = !*open);
                                }
                            >
                                <span aria-hidden="true">"▤"</span>
                                <span class="nav-parent-label">"브루잉"</span>
                                {chevron(brewing_expanded)}
                            </button>
                            <Show when=move || brewing_expanded.get()>
                                <ul id="nav-group-brewing" class="nav-sublist">
                                    {[Tab::Recipes, Tab::Timer, Tab::Notes]
                                        .into_iter()
                                        .map(|tab| {
                                            view! {
                                                <li>
                                                    <button
                                                        type="button"
                                                        class=move || if active_tab.get() == tab { "nav-btn nav-sub-btn active" } else { "nav-btn nav-sub-btn" }
                                                        aria-current=move || if active_tab.get() == tab { Some("page") } else { None }
                                                        on:click=move |_| switch_tab(tab)
                                                    >
                                                        <span>{tab.label()}</span>
                                                    </button>
                                                </li>
                                            }
                                        })
                                        .collect_view()}
                                </ul>
                            </Show>
                        </li>

                        <li class="nav-group">
                            <button
                                type="button"
                                class=move || if active_tab.get().is_manage() { "nav-btn nav-parent-btn has-active" } else { "nav-btn nav-parent-btn" }
                                aria-expanded=move || if manage_expanded.get() { "true" } else { "false" }
                                aria-controls="nav-group-manage"
                                data-tour="nav-manage"
                                on:click=move |_| {
                                    manage_expanded.update(|open| *open = !*open);
                                }
                            >
                                <span aria-hidden="true">"☕"</span>
                                <span class="nav-parent-label">"관리"</span>
                                {chevron(manage_expanded)}
                            </button>
                            <Show when=move || manage_expanded.get()>
                                <ul id="nav-group-manage" class="nav-sublist">
                                    <li>
                                        <button
                                            type="button"
                                            class=move || if active_tab.get() == Tab::Equipment { "nav-btn nav-sub-btn active" } else { "nav-btn nav-sub-btn" }
                                            aria-current=move || if active_tab.get() == Tab::Equipment { Some("page") } else { None }
                                            on:click=move |_| switch_tab(Tab::Equipment)
                                        >
                                            <span>{move || format!("기물 관리 ({})", equipment_count.get())}</span>
                                        </button>
                                    </li>
                                    <li>
                                        <button
                                            type="button"
                                            class=move || if active_tab.get() == Tab::Beans { "nav-btn nav-sub-btn active" } else { "nav-btn nav-sub-btn" }
                                            aria-current=move || if active_tab.get() == Tab::Beans { Some("page") } else { None }
                                            on:click=move |_| switch_tab(Tab::Beans)
                                        >
                                            <span>{move || format!("원두 관리 ({})", active_beans_count.get())}</span>
                                        </button>
                                    </li>
                                </ul>
                            </Show>
                        </li>

                        <li class="nav-group">
                            <button
                                type="button"
                                class=move || if active_tab.get().is_util() { "nav-btn nav-parent-btn has-active" } else { "nav-btn nav-parent-btn" }
                                aria-expanded=move || if util_expanded.get() { "true" } else { "false" }
                                aria-controls="nav-group-util"
                                data-tour="nav-util"
                                on:click=move |_| {
                                    util_expanded.update(|open| *open = !*open);
                                }
                            >
                                <span aria-hidden="true">"◔"</span>
                                <span class="nav-parent-label">"유틸"</span>
                                {chevron(util_expanded)}
                            </button>
                            <Show when=move || util_expanded.get()>
                                <ul id="nav-group-util" class="nav-sublist">
                                    {[Tab::FlavorWheel, Tab::Varieties, Tab::AiAssistant]
                                        .into_iter()
                                        .map(|tab| {
                                            view! {
                                                <li>
                                                    <button
                                                        type="button"
                                                        class=move || if active_tab.get() == tab { "nav-btn nav-sub-btn active" } else { "nav-btn nav-sub-btn" }
                                                        aria-current=move || if active_tab.get() == tab { Some("page") } else { None }
                                                        on:click=move |_| switch_tab(tab)
                                                    >
                                                        <span>{tab.label()}</span>
                                                    </button>
                                                </li>
                                            }
                                        })
                                        .collect_view()}
                                </ul>
                            </Show>
                        </li>

                        <li>
                            <button
                                type="button"
                                class=move || if active_tab.get() == Tab::Settings { "nav-btn active" } else { "nav-btn" }
                                aria-current=move || if active_tab.get() == Tab::Settings { Some("page") } else { None }
                                data-tour="nav-settings"
                                on:click=move |_| switch_tab(Tab::Settings)
                            >
                                <span aria-hidden="true">{Tab::Settings.icon()}</span>
                                <span>{Tab::Settings.label()}</span>
                            </button>
                        </li>
                    </ul>
                </nav>

                <div class="sidebar-footer stack" style="gap: 0.55rem;">
                    <div class="sidebar-stats">
                        <span>{move || format!("레시피 {}", recipes_count.get())}</span>
                        <span>{move || format!("노트 {}", notes_count.get())}</span>
                        <span>{move || format!("기물 {}", equipment_count.get())}</span>
                        <span>{move || format!("원두 {}", active_beans_count.get())}</span>
                    </div>
                    <button
                        type="button"
                        class="btn btn-sm"
                        data-tour="help-btn"
                        on:click=move |_| on_open_manual.run(())
                    >
                        "도움말 (?)"
                    </button>
                    <span class="sidebar-version">{APP_VERSION_LABEL}</span>
                </div>
            </aside>

            <div class="main-column">
                <header class="mobile-topbar">
                    <button
                        type="button"
                        class="mobile-topbar-brand"
                        aria-label="CofeStory 홈으로 이동"
                        on:click=move |_| switch_tab(Tab::Home)
                    >
                        <span class="mobile-topbar-icon" aria-hidden="true">
                            <img class="brand-icon brand-icon-light" src="/assets/icon-light.png" alt="" width="28" height="28" />
                            <img class="brand-icon brand-icon-dark" src="/assets/icon-dark.png" alt="" width="28" height="28" />
                        </span>
                        <span>"CofeStory"</span>
                    </button>
                    <span class="mobile-topbar-title">{move || active_tab.get().label()}</span>
                    <button
                        type="button"
                        class="btn help-btn"
                        aria-label="사용 매뉴얼 열기"
                        data-tour="mobile-help-btn"
                        on:click=move |_| on_open_manual.run(())
                    >
                        "?"
                    </button>
                </header>

                {move || {
                    let section = active_section.get();
                    (section.tabs().len() > 1).then(|| view! {
                        <nav class="mobile-subtabs" aria-label=format!("{} 하위 메뉴", section.label())>
                            {section
                                .tabs()
                                .iter()
                                .copied()
                                .map(|tab| {
                                    let is_active = move || active_tab.get() == tab;
                                    view! {
                                        <button
                                            type="button"
                                            class=move || if is_active() { "mobile-subtab active" } else { "mobile-subtab" }
                                            aria-current=move || is_active().then_some("page")
                                            on:click=move |_| switch_tab(tab)
                                        >
                                            {tab.label()}
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </nav>
                    })
                }}

                <main class="main-content">
                    <div class="toast-region" role="region" aria-label="알림" aria-live="polite">
                        {move || status.get().map(|(msg, is_error)| view! {
                            <div
                                class=if is_error { "toast-item status-banner error" } else { "toast-item status-banner success" }
                                on:mouseenter=move |_| toast_paused.set(true)
                                on:mouseleave=move |_| toast_paused.set(false)
                                on:focusin=move |_| toast_paused.set(true)
                                on:focusout=move |_| toast_paused.set(false)
                            >
                                <span>{msg}</span>
                                <button
                                    type="button"
                                    class="btn btn-sm"
                                    on:click=move |_| clear_notify.run(())
                                >
                                    "닫기"
                                </button>
                            </div>
                        })}
                    </div>

                    {move || match active_tab.get() {
                        Tab::Home => view! {
                            <HomeView
                                recipes_count=recipes_count
                                notes_count=notes_count
                                active_beans_count=active_beans_count
                                equipment_count=equipment_count
                                on_navigate=Callback::new(switch_tab)
                                on_open_manual=on_open_manual
                                on_open_tutorial=on_replay_tutorial
                            />
                        }.into_any(),
                        Tab::Recipes => view! {
                            <RecipesView
                                api=api
                                recipes=recipes
                                equipment=equipment
                                user_prefs=user_prefs
                                prefs_loaded=prefs_loaded
                                on_reload=reload_all
                                on_notify=on_notify
                                on_clear_notify=clear_notify
                                on_start_brew=on_start_brew
                            />
                        }.into_any(),
                        Tab::Timer => view! {
                            <BrewTimerView
                                recipes=recipes
                                selected_recipe_id=selected_timer_recipe
                                on_create_note_from_brew=on_create_note_from_brew
                            />
                        }.into_any(),
                        Tab::Notes => view! {
                            <CuppingNotesView
                                api=api
                                recipes=recipes
                                notes=notes
                                equipment=equipment
                                beans=beans
                                prefill=note_prefill
                                user_prefs=user_prefs
                                default_score_system=default_score_system
                                on_reload=reload_all
                                on_notify=on_notify
                                on_clear_notify=clear_notify
                            />
                        }.into_any(),
                        Tab::Equipment => view! {
                            <EquipmentView
                                api=api
                                equipment=equipment
                                on_reload=reload_all
                                on_notify=on_notify
                                on_clear_notify=clear_notify
                            />
                        }.into_any(),
                        Tab::Beans => view! {
                            <BeansView
                                api=api
                                beans=beans
                                roasteries=roasteries
                                user_prefs=user_prefs
                                prefs_loaded=prefs_loaded
                                on_reload=reload_all
                                on_notify=on_notify
                                on_clear_notify=clear_notify
                            />
                        }.into_any(),
                        Tab::FlavorWheel => view! {
                            <FlavorWheelView on_notify=on_notify />
                        }.into_any(),
                        Tab::Varieties => view! {
                            <CoffeeVarietiesView on_notify=on_notify />
                        }.into_any(),
                        Tab::AiAssistant => view! {
                            <AiAssistantView
                                api=api
                                on_reload=reload_all
                                on_notify=on_notify
                                on_open_settings=Callback::new(move |()| switch_tab(Tab::Settings))
                            />
                        }.into_any(),
                        Tab::Settings => view! {
                            <SettingsView
                                api=api
                                health=health
                                db_counts=db_counts
                                default_score_system=default_score_system
                                user_prefs=user_prefs
                                on_open_ai_assistant=Callback::new(move |()| switch_tab(Tab::AiAssistant))
                                on_open_manual=on_open_manual
                                on_replay_tutorial=on_replay_tutorial
                                on_mode_changed=reload_all
                                on_notify=on_notify
                            />
                        }.into_any(),
                    }}
                </main>
            </div>

            <nav class="mobile-nav" aria-label="모바일 메뉴">
                {NavSection::all()
                    .into_iter()
                    .map(|section| {
                        let is_active = move || active_section.get() == section;
                        view! {
                            <button
                                type="button"
                                class=move || if is_active() { "nav-btn active" } else { "nav-btn" }
                                aria-current=move || is_active().then_some("true")
                                data-tour=section.mobile_tour_anchor()
                                on:click=move |_| {
                                    if active_tab.get_untracked().section() != section
                                        && let Some(first) = section.tabs().first()
                                    {
                                        switch_tab(*first);
                                    }
                                }
                            >
                                <span aria-hidden="true">{section.icon()}</span>
                                <span>{section.label()}</span>
                            </button>
                        }
                    })
                    .collect_view()}
            </nav>

            <ManualModal open=manual_open on_replay_tutorial=on_replay_tutorial />
            <TutorialModal open=tutorial_open on_finish=on_finish_tutorial />
        </div>
    }
}
