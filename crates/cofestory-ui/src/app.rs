use cofestory_core::{
    Bean, CuppingNote, DbSnapshotCounts, EquipmentItem, HealthStatus, NoteFilter, Recipe, Roastery,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::brew_timer::BrewTimerView;
use crate::components::cupping_notes::{BrewDraftPrefill, CuppingNotesView};
use crate::components::flavor_wheel::FlavorWheelView;
use crate::components::inventory::{BeansView, EquipmentView};
use crate::components::recipes::RecipesView;
use crate::components::settings::SettingsView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Recipes,
    Timer,
    Notes,
    Equipment,
    Beans,
    FlavorWheel,
    Settings,
}

impl Tab {
    const fn mobile_all() -> [Self; 7] {
        [
            Self::Recipes,
            Self::Timer,
            Self::Notes,
            Self::Equipment,
            Self::Beans,
            Self::FlavorWheel,
            Self::Settings,
        ]
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Recipes => "레시피",
            Self::Timer => "타이머",
            Self::Notes => "커피 노트",
            Self::Equipment => "기물 관리",
            Self::Beans => "원두 관리",
            Self::FlavorWheel => "플레이버 휠",
            Self::Settings => "설정",
        }
    }

    const fn short_label(self) -> &'static str {
        match self {
            Self::Recipes => "레시피",
            Self::Timer => "타이머",
            Self::Notes => "노트",
            Self::Equipment => "기물",
            Self::Beans => "원두",
            Self::FlavorWheel => "휠",
            Self::Settings => "설정",
        }
    }

    const fn short_icon(self) -> &'static str {
        match self {
            Self::Recipes => "▤",
            Self::Timer => "◷",
            Self::Notes => "✎",
            Self::Equipment => "⚙",
            Self::Beans => "☕",
            Self::FlavorWheel => "◔",
            Self::Settings => "☰",
        }
    }

    const fn is_inventory(self) -> bool {
        matches!(self, Self::Equipment | Self::Beans)
    }
}

#[component]
pub fn App() -> impl IntoView {
    let active_tab = RwSignal::new(Tab::Recipes);
    let inventory_expanded = RwSignal::new(true);
    let api = RwSignal::new(ApiClient::from_stored_config());
    let recipes = RwSignal::new(Vec::<Recipe>::new());
    let notes = RwSignal::new(Vec::<CuppingNote>::new());
    let equipment = RwSignal::new(Vec::<EquipmentItem>::new());
    let beans = RwSignal::new(Vec::<Bean>::new());
    let roasteries = RwSignal::new(Vec::<Roastery>::new());
    let health = RwSignal::new(Option::<HealthStatus>::None);
    let selected_timer_recipe = RwSignal::new(Option::<Uuid>::None);
    let note_prefill = RwSignal::new(Option::<BrewDraftPrefill>::None);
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

    let switch_tab = move |tab: Tab| {
        if active_tab.get_untracked() != tab {
            clear_notify.run(());
            if tab.is_inventory() {
                inventory_expanded.set(true);
            }
            active_tab.set(tab);
        }
    };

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
                Err(err) => on_notify.run((err, true)),
            }
            match client.list_notes(&NoteFilter::default()).await {
                Ok(list) => notes.set(list),
                Err(err) => on_notify.run((err, true)),
            }
            match client.list_equipment(None).await {
                Ok(list) => equipment.set(list),
                Err(err) => on_notify.run((err, true)),
            }
            match client.list_beans().await {
                Ok(list) => beans.set(list),
                Err(err) => on_notify.run((err, true)),
            }
            match client.list_roasteries().await {
                Ok(list) => roasteries.set(list),
                Err(err) => on_notify.run((err, true)),
            }
        });
    });

    Effect::new(move |_| {
        reload_all.run(());
    });

    let on_start_brew = Callback::new(move |recipe_id: Uuid| {
        clear_notify.run(());
        selected_timer_recipe.set(Some(recipe_id));
        active_tab.set(Tab::Timer);
    });

    let on_create_note_from_brew =
        Callback::new(move |(recipe_id, total_time_sec): (Uuid, u32)| {
            clear_notify.run(());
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
                        {[Tab::Recipes, Tab::Timer, Tab::Notes]
                            .into_iter()
                            .map(|tab| {
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class=move || if active_tab.get() == tab { "nav-btn active" } else { "nav-btn" }
                                            aria-current=move || if active_tab.get() == tab { Some("page") } else { None }
                                            on:click=move |_| switch_tab(tab)
                                        >
                                            <span aria-hidden="true">{tab.short_icon()}</span>
                                            <span>{tab.label()}</span>
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()}

                        <li class="nav-group">
                            <button
                                type="button"
                                class=move || if active_tab.get().is_inventory() { "nav-btn nav-parent-btn has-active" } else { "nav-btn nav-parent-btn" }
                                aria-expanded=move || if inventory_expanded.get() { "true" } else { "false" }
                                on:click=move |_| {
                                    inventory_expanded.update(|open| *open = !*open);
                                }
                            >
                                <span aria-hidden="true">"☕"</span>
                                <span class="nav-parent-label">"기물/원두"</span>
                                <svg
                                    class=move || if inventory_expanded.get() { "combobox-chevron open" } else { "combobox-chevron" }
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
                            </button>
                            <Show when=move || inventory_expanded.get()>
                                <ul class="nav-sublist">
                                    <li>
                                        <button
                                            type="button"
                                            class=move || if active_tab.get() == Tab::Equipment { "nav-btn nav-sub-btn active" } else { "nav-btn nav-sub-btn" }
                                            aria-current=move || if active_tab.get() == Tab::Equipment { Some("page") } else { None }
                                            on:click=move |_| switch_tab(Tab::Equipment)
                                        >
                                            <span>{move || format!("기물 관리 ({})", equipment.get().len())}</span>
                                        </button>
                                    </li>
                                    <li>
                                        <button
                                            type="button"
                                            class=move || if active_tab.get() == Tab::Beans { "nav-btn nav-sub-btn active" } else { "nav-btn nav-sub-btn" }
                                            aria-current=move || if active_tab.get() == Tab::Beans { Some("page") } else { None }
                                            on:click=move |_| switch_tab(Tab::Beans)
                                        >
                                            <span>{move || {
                                                let active = beans.get().iter().filter(|b| !b.is_archived).count();
                                                format!("원두 관리 ({active})")
                                            }}</span>
                                        </button>
                                    </li>
                                </ul>
                            </Show>
                        </li>

                        {[Tab::FlavorWheel, Tab::Settings]
                            .into_iter()
                            .map(|tab| {
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class=move || if active_tab.get() == tab { "nav-btn active" } else { "nav-btn" }
                                            aria-current=move || if active_tab.get() == tab { Some("page") } else { None }
                                            on:click=move |_| switch_tab(tab)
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
                    Tab::Recipes => view! {
                        <RecipesView
                            api=api
                            recipes=recipes
                            equipment=equipment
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
                            on_reload=reload_all
                            on_notify=on_notify
                            on_clear_notify=clear_notify
                        />
                    }.into_any(),
                    Tab::FlavorWheel => view! {
                        <FlavorWheelView on_notify=on_notify />
                    }.into_any(),
                    Tab::Settings => view! {
                        <SettingsView
                            api=api
                            health=health
                            db_counts=db_counts
                            on_mode_changed=reload_all
                            on_notify=on_notify
                        />
                    }.into_any(),
                }}
            </main>

            <nav class="mobile-nav" aria-label="모바일 메뉴">
                {Tab::mobile_all()
                    .into_iter()
                    .map(|tab| {
                        view! {
                            <button
                                type="button"
                                class=move || if active_tab.get() == tab { "nav-btn active" } else { "nav-btn" }
                                aria-current=move || if active_tab.get() == tab { Some("page") } else { None }
                                on:click=move |_| switch_tab(tab)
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
