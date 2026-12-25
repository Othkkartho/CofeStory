use cofestory_core::{Bean, CuppingNote, EquipmentItem, HealthStatus, NoteFilter, Recipe};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::brew_timer::BrewTimerView;
use crate::components::cupping_notes::{BrewDraftPrefill, CuppingNotesView};
use crate::components::flavor_wheel::FlavorWheelView;
use crate::components::inventory::InventoryView;
use crate::components::recipes::RecipesView;
use crate::components::settings::SettingsView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Recipes,
    Timer,
    Notes,
    Inventory,
    FlavorWheel,
    Settings,
}

impl Tab {
    const fn all() -> [Self; 6] {
        [
            Self::Recipes,
            Self::Timer,
            Self::Notes,
            Self::Inventory,
            Self::FlavorWheel,
            Self::Settings,
        ]
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Recipes => "레시피",
            Self::Timer => "타이머",
            Self::Notes => "커핑 노트",
            Self::Inventory => "기물/원두",
            Self::FlavorWheel => "플레이버 휠",
            Self::Settings => "설정",
        }
    }

    const fn short_label(self) -> &'static str {
        match self {
            Self::Recipes => "레시피",
            Self::Timer => "타이머",
            Self::Notes => "노트",
            Self::Inventory => "기물/원두",
            Self::FlavorWheel => "휠",
            Self::Settings => "설정",
        }
    }

    const fn short_icon(self) -> &'static str {
        match self {
            Self::Recipes => "▤",
            Self::Timer => "◷",
            Self::Notes => "✎",
            Self::Inventory => "☕",
            Self::FlavorWheel => "◔",
            Self::Settings => "⚙",
        }
    }
}

#[component]
pub fn App() -> impl IntoView {
    let active_tab = RwSignal::new(Tab::Recipes);
    let api = RwSignal::new(ApiClient::from_stored_config());
    let recipes = RwSignal::new(Vec::<Recipe>::new());
    let notes = RwSignal::new(Vec::<CuppingNote>::new());
    let equipment = RwSignal::new(Vec::<EquipmentItem>::new());
    let beans = RwSignal::new(Vec::<Bean>::new());
    let health = RwSignal::new(Option::<HealthStatus>::None);
    let selected_timer_recipe = RwSignal::new(Option::<Uuid>::None);
    let note_prefill = RwSignal::new(Option::<BrewDraftPrefill>::None);
    let status = RwSignal::new(Option::<(String, bool)>::None);

    let on_notify = Callback::new(move |(msg, is_error): (String, bool)| {
        status.set(Some((msg, is_error)));
    });

    let reload_all = Callback::new(move |()| {
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Ok(h) = client.health().await {
                health.set(Some(h));
            } else {
                health.set(None);
            }
            match client.list_recipes().await {
                Ok(list) => {
                    if selected_timer_recipe.get_untracked().is_none()
                        && let Some(first) = list.first()
                    {
                        selected_timer_recipe.set(Some(first.id));
                    }
                    recipes.set(list);
                }
                Err(err) => status.set(Some((err, true))),
            }
            match client.list_notes(&NoteFilter::default()).await {
                Ok(list) => notes.set(list),
                Err(err) => status.set(Some((err, true))),
            }
            match client.list_equipment(None).await {
                Ok(list) => equipment.set(list),
                Err(err) => status.set(Some((err, true))),
            }
            match client.list_beans().await {
                Ok(list) => beans.set(list),
                Err(err) => status.set(Some((err, true))),
            }
        });
    });

    Effect::new(move |_| {
        reload_all.run(());
    });

    let on_start_brew = Callback::new(move |recipe_id: Uuid| {
        selected_timer_recipe.set(Some(recipe_id));
        active_tab.set(Tab::Timer);
    });

    let on_create_note_from_brew =
        Callback::new(move |(recipe_id, total_time_sec): (Uuid, u32)| {
            note_prefill.set(Some(BrewDraftPrefill {
                recipe_id,
                total_time_sec,
            }));
            active_tab.set(Tab::Notes);
        });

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
                        {Tab::all()
                            .into_iter()
                            .map(|tab| {
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class=move || if active_tab.get() == tab { "nav-btn active" } else { "nav-btn" }
                                            aria-current=move || if active_tab.get() == tab { Some("page") } else { None }
                                            on:click=move |_| active_tab.set(tab)
                                        >
                                            <span aria-hidden="true">{tab.short_icon()}</span>
                                            <span>{tab.label()}</span>
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </nav>

                <div class="sidebar-footer stack" style="gap: 0.55rem;">
                    <span class="mode-pill">{move || api.get().mode().label()}</span>
                    <div class="sidebar-stats">
                        <span>{move || format!("레시피 {}", recipes.get().len())}</span>
                        <span>{move || format!("노트 {}", notes.get().len())}</span>
                        <span>{move || format!("기물 {}", equipment.get().len())}</span>
                        <span>{move || format!("원두 {}", beans.get().iter().filter(|b| !b.is_archived).count())}</span>
                    </div>
                </div>
            </aside>

            <main class="main-content">
                <div aria-live="polite" role="status">
                    {move || status.get().map(|(msg, is_error)| view! {
                        <div class=if is_error { "status-banner error" } else { "status-banner success" }>
                            <span>{msg}</span>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| status.set(None)
                            >
                                "닫기"
                            </button>
                        </div>
                    })}
                </div>

                {move || match active_tab.get() {
                    Tab::Recipes => view! {
                        <RecipesView
                            api=api
                            recipes=recipes
                            equipment=equipment
                            on_reload=reload_all
                            on_notify=on_notify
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
                            on_reload=reload_all
                            on_notify=on_notify
                        />
                    }.into_any(),
                    Tab::Inventory => view! {
                        <InventoryView
                            api=api
                            equipment=equipment
                            beans=beans
                            on_reload=reload_all
                            on_notify=on_notify
                        />
                    }.into_any(),
                    Tab::FlavorWheel => view! {
                        <FlavorWheelView on_notify=on_notify />
                    }.into_any(),
                    Tab::Settings => view! {
                        <SettingsView
                            api=api
                            health=health
                            on_mode_changed=reload_all
                            on_notify=on_notify
                        />
                    }.into_any(),
                }}
            </main>

            <nav class="mobile-nav" aria-label="모바일 메뉴">
                {Tab::all()
                    .into_iter()
                    .map(|tab| {
                        view! {
                            <button
                                type="button"
                                class=move || if active_tab.get() == tab { "nav-btn active" } else { "nav-btn" }
                                aria-current=move || if active_tab.get() == tab { Some("page") } else { None }
                                on:click=move |_| active_tab.set(tab)
                            >
                                <span aria-hidden="true">{tab.short_icon()}</span>
                                <span>{tab.short_label()}</span>
                            </button>
                        }
                    })
                    .collect_view()}
            </nav>
        </div>
    }
}
