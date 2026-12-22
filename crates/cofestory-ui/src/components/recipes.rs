use cofestory_core::{CreateRecipeRequest, PourStep, Recipe, UpdateRecipeRequest};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::confirm_dialog::ConfirmDialog;

#[derive(Debug, Clone)]
struct PourRowDraft {
    key: u64,
    water_g: String,
    interval_sec: String,
}

#[component]
pub fn RecipesView(
    api: RwSignal<ApiClient>,
    recipes: RwSignal<Vec<Recipe>>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    on_start_brew: Callback<Uuid>,
) -> impl IntoView {
    let search_q = RwSignal::new(String::new());
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let show_form = RwSignal::new(false);
    let saving = RwSignal::new(false);

    let name = RwSignal::new(String::new());
    let grinder = RwSignal::new(String::new());
    let dripper = RwSignal::new(String::new());
    let ref_coffee_g = RwSignal::new("16".to_string());
    let memo = RwSignal::new(String::new());
    let next_row_key = RwSignal::new(5u64);
    let pours = RwSignal::new(default_pour_drafts());

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let open_create = move |_| {
        editing_id.set(None);
        name.set(String::new());
        grinder.set(String::new());
        dripper.set(String::new());
        ref_coffee_g.set("16".to_string());
        memo.set(String::new());
        pours.set(default_pour_drafts());
        next_row_key.set(5);
        show_form.set(true);
    };

    let open_edit = move |recipe: Recipe| {
        editing_id.set(Some(recipe.id));
        name.set(recipe.name);
        grinder.set(recipe.grinder);
        dripper.set(recipe.dripper);
        ref_coffee_g.set(format_input_num(recipe.ref_coffee_g));
        memo.set(recipe.memo.unwrap_or_default());
        let rows: Vec<PourRowDraft> = recipe
            .pours
            .into_iter()
            .enumerate()
            .map(|(i, p)| PourRowDraft {
                key: i as u64 + 1,
                water_g: format_input_num(p.water_g),
                interval_sec: p.interval_sec.to_string(),
            })
            .collect();
        next_row_key.set(rows.len() as u64 + 1);
        pours.set(rows);
        show_form.set(true);
    };

    let add_pour = move |_| {
        let key = next_row_key.get_untracked();
        next_row_key.set(key + 1);
        pours.update(|list| {
            list.push(PourRowDraft {
                key,
                water_g: "60".to_string(),
                interval_sec: "45".to_string(),
            });
        });
    };

    let preview_summary = Memo::new(move |_| {
        let coffee = ref_coffee_g.get().trim().parse::<f64>().unwrap_or(0.0);
        let parsed_pours: Vec<PourStep> = pours
            .get()
            .into_iter()
            .enumerate()
            .map(|(idx, row)| PourStep {
                step_order: u8::try_from(idx + 1).unwrap_or(u8::MAX),
                water_g: row.water_g.trim().parse::<f64>().unwrap_or(0.0),
                interval_sec: if idx == 0 {
                    0
                } else {
                    row.interval_sec.trim().parse::<u32>().unwrap_or(0)
                },
            })
            .collect();
        let total_water: f64 = parsed_pours.iter().map(|p| p.water_g).sum();
        let ratio = if coffee > 0.0 {
            format!("1 : {:.1}", total_water / coffee)
        } else {
            "-".to_string()
        };
        (total_water, ratio, parsed_pours.len())
    });

    let handle_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }

        let coffee_val = match ref_coffee_g.get_untracked().trim().parse::<f64>() {
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => {
                on_notify.run(("기준 커피 양은 0보다 큰 숫자여야 합니다.".to_string(), true));
                return;
            }
        };

        let mut steps = Vec::new();
        for (idx, row) in pours.get_untracked().into_iter().enumerate() {
            let water_g = match row.water_g.trim().parse::<f64>() {
                Ok(v) if v > 0.0 && v.is_finite() => v,
                _ => {
                    on_notify.run((
                        format!("{}차 물량은 0보다 큰 숫자여야 합니다.", idx + 1),
                        true,
                    ));
                    return;
                }
            };
            let interval_sec = if idx == 0 {
                0
            } else {
                match row.interval_sec.trim().parse::<u32>() {
                    Ok(v) => v,
                    Err(_) => {
                        on_notify.run((
                            format!("{}차 시간 간격은 0 이상의 정수(초)여야 합니다.", idx + 1),
                            true,
                        ));
                        return;
                    }
                }
            };
            let step_order = match u8::try_from(idx + 1) {
                Ok(o) => o,
                Err(_) => {
                    on_notify.run(("차수는 최대 255차까지 지원합니다.".to_string(), true));
                    return;
                }
            };
            steps.push(PourStep {
                step_order,
                water_g,
                interval_sec,
            });
        }

        let memo_opt = {
            let m = memo.get_untracked();
            if m.trim().is_empty() { None } else { Some(m) }
        };
        let target_id = editing_id.get_untracked();
        let client = api.get_untracked();
        let name_val = name.get_untracked();
        let grinder_val = grinder.get_untracked();
        let dripper_val = dripper.get_untracked();

        saving.set(true);
        leptos::task::spawn_local(async move {
            let result = match target_id {
                None => {
                    let req = CreateRecipeRequest {
                        name: name_val,
                        grinder: grinder_val,
                        dripper: dripper_val,
                        ref_coffee_g: coffee_val,
                        pours: steps,
                        memo: memo_opt,
                    };
                    client
                        .create_recipe(&req)
                        .await
                        .map(|_| "레시피를 저장했습니다.")
                }
                Some(id) => {
                    let req = UpdateRecipeRequest {
                        name: name_val,
                        grinder: grinder_val,
                        dripper: dripper_val,
                        ref_coffee_g: coffee_val,
                        pours: steps,
                        memo: memo_opt,
                    };
                    client
                        .update_recipe(id, &req)
                        .await
                        .map(|_| "레시피를 수정했습니다.")
                }
            };
            saving.set(false);
            match result {
                Ok(msg) => {
                    show_form.set(false);
                    on_notify.run((msg.to_string(), false));
                    on_reload.run(());
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let filtered_recipes = Memo::new(move |_| {
        let q = search_q.get().trim().to_lowercase();
        recipes
            .get()
            .into_iter()
            .filter(|r| {
                q.is_empty()
                    || r.name.to_lowercase().contains(&q)
                    || r.grinder.to_lowercase().contains(&q)
                    || r.dripper.to_lowercase().contains(&q)
                    || r.memo.as_deref().unwrap_or("").to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });

    let on_confirm_delete = Callback::new(move |()| {
        if let Some(id) = delete_target.get_untracked() {
            let client = api.get_untracked();
            leptos::task::spawn_local(async move {
                match client.delete_recipe(id).await {
                    Ok(()) => {
                        on_notify.run(("레시피를 삭제(소프트 삭제)했습니다.".to_string(), false));
                        on_reload.run(());
                    }
                    Err(err) => on_notify.run((err, true)),
                }
            });
        }
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    let on_cancel_delete = Callback::new(move |()| {
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    view! {
        <section>
            <div class="page-header">
                <div>
                    <h1>"고정 레시피"</h1>
                    <p>"그라인더, 드리퍼, 기준 커피 양과 차수별 물량·간격을 관리합니다."</p>
                </div>
                <button type="button" class="btn btn-primary" on:click=open_create>
                    "+ 새 레시피"
                </button>
            </div>

            <search>
                <form class="filter-bar" on:submit=move |ev| ev.prevent_default()>
                    <div class="field grow">
                        <label for="recipe-search">"레시피 검색"</label>
                        <input
                            id="recipe-search"
                            name="q"
                            type="search"
                            placeholder="레시피명, 그라인더, 드리퍼로 검색..."
                            prop:value=move || search_q.get()
                            on:input=move |ev| search_q.set(event_target_value(&ev))
                        />
                    </div>
                </form>
            </search>

            <Show when=move || show_form.get()>
                <form class="card stack" style="margin-block-end: 1.5rem;" on:submit=handle_submit>
                    <div class="row-between">
                        <h2 class="card-title">
                            {move || if editing_id.get().is_some() { "레시피 수정" } else { "새 레시피 등록" }}
                        </h2>
                        <button type="button" class="btn btn-sm" on:click=move |_| show_form.set(false)>
                            "닫기"
                        </button>
                    </div>

                    <div class="form-grid">
                        <div class="field">
                            <label for="recipe-name">"레시피명 *"</label>
                            <input
                                id="recipe-name"
                                name="name"
                                type="text"
                                required
                                placeholder="예: V60 4:6 16g"
                                prop:value=move || name.get()
                                on:input=move |ev| name.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-grinder">"그라인더 *"</label>
                            <input
                                id="recipe-grinder"
                                name="grinder"
                                type="text"
                                required
                                placeholder="예: Comandante C40"
                                prop:value=move || grinder.get()
                                on:input=move |ev| grinder.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-dripper">"드리퍼 *"</label>
                            <input
                                id="recipe-dripper"
                                name="dripper"
                                type="text"
                                required
                                placeholder="예: Hario V60"
                                prop:value=move || dripper.get()
                                on:input=move |ev| dripper.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-coffee">"기준 커피 양 (g) *"</label>
                            <input
                                id="recipe-coffee"
                                name="ref_coffee_g"
                                type="number"
                                step="0.1"
                                min="0.1"
                                required
                                prop:value=move || ref_coffee_g.get()
                                on:input=move |ev| ref_coffee_g.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    <div class="stack">
                        <div class="row-between">
                            <strong>"차수별 물량 및 간격"</strong>
                            <button type="button" class="btn btn-sm" on:click=add_pour>
                                "+ 차수 추가"
                            </button>
                        </div>
                        <span class="hint">"1차(뜸들이기)의 간격은 0초로 고정되며, 2차부터는 직전 차수와의 대기 시간(초)을 입력합니다."</span>

                        <For
                            each={move || pours.get().into_iter().enumerate().collect::<Vec<_>>()}
                            key={|(_, row)| row.key}
                            children={move |(idx, row)| {
                                let row_key = row.key;
                                let is_first = idx == 0;
                                view! {
                                    <div class="pour-row">
                                        <span class="metric-chip">{format!("{}차", idx + 1)}</span>
                                        <div class="field">
                                            <label for=format!("pour-w-{row_key}")>"물량 (g)"</label>
                                            <input
                                                id=format!("pour-w-{row_key}")
                                                type="number"
                                                step="0.5"
                                                min="1"
                                                required
                                                prop:value=move || {
                                                    pours.get().iter().find(|r| r.key == row_key).map(|r| r.water_g.clone()).unwrap_or_default()
                                                }
                                                on:input=move |ev| {
                                                    let val = event_target_value(&ev);
                                                    pours.update(|list| {
                                                        if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                            item.water_g = val;
                                                        }
                                                    });
                                                }
                                            />
                                        </div>
                                        <div class="field">
                                            <label for=format!("pour-i-{row_key}")>"간격 (초)"</label>
                                            <input
                                                id=format!("pour-i-{row_key}")
                                                type="number"
                                                step="1"
                                                min="0"
                                                disabled=is_first
                                                prop:value=move || {
                                                    if is_first {
                                                        "0".to_string()
                                                    } else {
                                                        pours.get().iter().find(|r| r.key == row_key).map(|r| r.interval_sec.clone()).unwrap_or_default()
                                                    }
                                                }
                                                on:input=move |ev| {
                                                    let val = event_target_value(&ev);
                                                    pours.update(|list| {
                                                        if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                            item.interval_sec = val;
                                                        }
                                                    });
                                                }
                                            />
                                        </div>
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-danger"
                                            disabled=move || pours.get().len() <= 1
                                            on:click=move |_| {
                                                pours.update(|list| {
                                                    if list.len() > 1 {
                                                        list.retain(|r| r.key != row_key);
                                                    }
                                                });
                                            }
                                        >
                                            "삭제"
                                        </button>
                                    </div>
                                }
                            }}
                        />

                        <div class="metric-strip">
                            {move || {
                                let (total_water, ratio, count) = preview_summary.get();
                                view! {
                                    <span class="metric-chip">{format!("총 {count}차")}</span>
                                    <span class="metric-chip">{format!("기준 총 물량: {total_water:.1}g")}</span>
                                    <span class="metric-chip positive">{format!("기준 비율: {ratio}")}</span>
                                }
                            }}
                        </div>
                    </div>

                    <div class="field">
                        <label for="recipe-memo">"메모"</label>
                        <textarea
                            id="recipe-memo"
                            name="memo"
                            placeholder="필터 종류, 푸어 스타일, 주의사항 등..."
                            prop:value=move || memo.get()
                            on:input=move |ev| memo.set(event_target_value(&ev))
                        ></textarea>
                    </div>

                    <div class="row" style="justify-content: flex-end;">
                        <button type="button" class="btn" on:click=move |_| show_form.set(false)>
                            "취소"
                        </button>
                        <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                            {move || if saving.get() { "저장 중..." } else { "레시피 저장" }}
                        </button>
                    </div>
                </form>
            </Show>

            {move || {
                let items = filtered_recipes.get();
                if items.is_empty() {
                    view! {
                        <div class="empty-state">
                            <p>"등록된 레시피가 없습니다. 새 레시피를 추가해 브루잉 기록을 시작해 보세요."</p>
                        </div>
                    }
                    .into_any()
                } else {
                    view! {
                        <div class="card-grid">
                            {items
                                .into_iter()
                                .map(|recipe| {
                                    let recipe_for_edit = recipe.clone();
                                    let recipe_id = recipe.id;
                                    let recipe_name_for_del = recipe.name.clone();
                                    let total_water = recipe.ref_total_water_g();
                                    let ratio = recipe.ref_ratio_formatted();
                                    let summary = recipe.pour_summary();
                                    view! {
                                        <article class="card stack">
                                            <div>
                                                <h2 class="card-title">{recipe.name}</h2>
                                                <p class="card-meta" style="margin: 0.2rem 0 0;">
                                                    {format!("{} · {}", recipe.dripper, recipe.grinder)}
                                                </p>
                                            </div>

                                            <div class="metric-strip">
                                                <span class="metric-chip">{format!("원두 {:.1}g", recipe.ref_coffee_g)}</span>
                                                <span class="metric-chip">{format!("물 {total_water:.1}g")}</span>
                                                <span class="metric-chip positive">{ratio}</span>
                                            </div>

                                            <p class="pour-summary">{summary}</p>

                                            {recipe.memo.map(|m| view! {
                                                <p class="card-meta" style="margin: 0;">{m}</p>
                                            })}

                                            <div class="row" style="margin-block-start: auto;">
                                                <button
                                                    type="button"
                                                    class="btn btn-primary btn-sm"
                                                    on:click=move |_| on_start_brew.run(recipe_id)
                                                >
                                                    "브루잉 시작"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn btn-sm"
                                                    on:click=move |_| open_edit(recipe_for_edit.clone())
                                                >
                                                    "수정"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn btn-sm btn-danger"
                                                    on:click=move |_| {
                                                        delete_target.set(Some(recipe_id));
                                                        set_confirm_title.set("레시피 삭제".to_string());
                                                        set_confirm_message.set(format!(
                                                            "'{recipe_name_for_del}' 레시피를 삭제하시겠습니까? 동기화 충돌 방지를 위해 소프트 삭제됩니다."
                                                        ));
                                                        set_confirm_open.set(true);
                                                    }
                                                >
                                                    "삭제"
                                                </button>
                                            </div>
                                        </article>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                    .into_any()
                }
            }}

            <ConfirmDialog
                open=confirm_open
                title=confirm_title
                message=confirm_message
                confirm_label="삭제"
                on_confirm=on_confirm_delete
                on_cancel=on_cancel_delete
            />
        </section>
    }
}

fn default_pour_drafts() -> Vec<PourRowDraft> {
    vec![
        PourRowDraft {
            key: 1,
            water_g: "45".to_string(),
            interval_sec: "0".to_string(),
        },
        PourRowDraft {
            key: 2,
            water_g: "60".to_string(),
            interval_sec: "45".to_string(),
        },
        PourRowDraft {
            key: 3,
            water_g: "60".to_string(),
            interval_sec: "45".to_string(),
        },
        PourRowDraft {
            key: 4,
            water_g: "75".to_string(),
            interval_sec: "45".to_string(),
        },
    ]
}

fn format_input_num(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}
