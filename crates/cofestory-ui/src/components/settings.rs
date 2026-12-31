use cofestory_core::{
    AiConfigDto, AiProvider, CloudBackendConfig, DbImportMode, DbImportRequest, DbImportResultDto,
    DbSnapshotCounts, HealthStatus, QuotaOverrideRequest, SaveGoogleCredentialsRequest,
    ScoreSystem, SyncOverviewDto, SyncResultDto, SyncSnapshot, SyncTriggerMode,
    UpdateAiConfigRequest, UpdateSyncSettingsRequest, UserPreferences,
};
use leptos::prelude::*;

use crate::api::{
    ApiClient, SaveJsonOutcome, apply_theme_preference, copy_text_to_clipboard,
    derive_https_remote_origin, normalize_https_remote_origin, read_remote_url,
    read_theme_preference, save_json_file, write_default_score_system, write_remote_url,
};
use crate::components::confirm_dialog::ConfirmDialog;

#[component]
pub fn SettingsView(
    api: RwSignal<ApiClient>,
    health: RwSignal<Option<HealthStatus>>,
    db_counts: Signal<DbSnapshotCounts>,
    default_score_system: RwSignal<ScoreSystem>,
    user_prefs: RwSignal<UserPreferences>,
    on_mode_changed: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let theme = RwSignal::new(read_theme_preference());
    let remote_url = RwSignal::new(read_remote_url().unwrap_or_default());

    let db_exporting = RwSignal::new(false);
    let db_importing = RwSignal::new(false);
    let import_mode = RwSignal::new(DbImportMode::Merge);
    let import_file_ref = NodeRef::<leptos::html::Input>::new();
    let import_filename = RwSignal::new(Option::<String>::None);
    let pending_import = RwSignal::new(Option::<SyncSnapshot>::None);
    let import_error = RwSignal::new(Option::<String>::None);
    let last_import = RwSignal::new(Option::<DbImportResultDto>::None);
    let (replace_confirm_open, set_replace_confirm_open) = signal(false);
    let (replace_confirm_title, set_replace_confirm_title) = signal(String::new());
    let (replace_confirm_message, set_replace_confirm_message) = signal(String::new());

    let sync_overview = RwSignal::new(Option::<SyncOverviewDto>::None);
    let trigger_mode = RwSignal::new(SyncTriggerMode::Manual);
    let g_client_id = RwSignal::new(String::new());
    let g_client_secret = RwSignal::new(String::new());
    let g_busy = RwSignal::new(false);
    let g_connecting = RwSignal::new(false);

    let override_dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let override_ack = RwSignal::new(false);
    let override_busy = RwSignal::new(false);

    let provider = RwSignal::new("local_fs".to_string());
    let root = RwSignal::new("/".to_string());
    let endpoint = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let access_token = RwSignal::new(String::new());
    let syncing = RwSignal::new(false);
    let last_sync = RwSignal::new(Option::<SyncResultDto>::None);

    // AI integration & MCP state
    let ai_config = RwSignal::new(Option::<AiConfigDto>::None);
    let ai_provider = RwSignal::new(AiProvider::Anthropic);
    let ai_model = RwSignal::new(AiProvider::Anthropic.default_model().to_string());
    let ai_api_key = RwSignal::new(String::new());
    let ai_busy = RwSignal::new(false);
    let copy_feedback = RwSignal::new(Option::<String>::None);
    let mcp_public_url_input = RwSignal::new(
        user_prefs
            .get_untracked()
            .remote_mcp_url
            .unwrap_or_default(),
    );
    let mcp_url_saving = RwSignal::new(false);

    Effect::new(move |_| {
        let saved = user_prefs.get().remote_mcp_url.unwrap_or_default();
        if !saved.is_empty() && mcp_public_url_input.get_untracked().trim().is_empty() {
            let _ = mcp_public_url_input.try_set(saved);
        }
    });

    let load_ai_config = move || {
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Ok(cfg) = client.get_ai_config().await {
                let _ = ai_provider.try_set(cfg.active_provider);
                let _ = ai_model.try_set(cfg.model.clone());
                let _ = ai_config.try_set(Some(cfg));
            }
        });
    };

    let load_overview = move || {
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            match client.get_sync_overview().await {
                Ok(ov) => {
                    let _ = trigger_mode.try_set(ov.settings.trigger_mode);
                    let _ = sync_overview.try_set(Some(ov));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    Effect::new(move |_| {
        let _ = api.get();
        let _ = last_import.try_set(None);
        load_overview();
        load_ai_config();
    });

    let clear_import_selection = move || {
        let _ = import_filename.try_set(None);
        let _ = pending_import.try_set(None);
        let _ = import_error.try_set(None);
        if let Some(el) = import_file_ref.get() {
            let input: &web_sys::HtmlInputElement = &el;
            input.set_value("");
        }
    };

    let on_export_db = move |_| {
        if db_exporting.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        let mode_slug = client.mode().file_slug();
        let mode_label = client.mode().label();
        db_exporting.set(true);
        leptos::task::spawn_local(async move {
            let res = client.export_database().await;
            match res {
                Ok(snapshot) => {
                    let counts = snapshot.counts();
                    match serde_json::to_string_pretty(&snapshot) {
                        Ok(json) => {
                            let filename = format!(
                                "cofestory-db-{mode_slug}-{}.json",
                                chrono::Utc::now().format("%Y%m%d-%H%M%S")
                            );
                            match save_json_file(&filename, &json).await {
                                #[cfg(not(feature = "tauri"))]
                                Ok(
                                    SaveJsonOutcome::Saved(target)
                                    | SaveJsonOutcome::Downloaded(target),
                                ) => {
                                    on_notify.run((
                                        format!(
                                            "[{mode_label}] 내보내기 완료 ({target}): 레시피 {} · 노트 {} · 기물 {} · 원두 {} · 로스터리 {}",
                                            counts.recipes,
                                            counts.cupping_notes,
                                            counts.equipment,
                                            counts.beans,
                                            counts.roasteries
                                        ),
                                        false,
                                    ));
                                }
                                #[cfg(feature = "tauri")]
                                Ok(SaveJsonOutcome::Saved(target)) => {
                                    on_notify.run((
                                        format!(
                                            "[{mode_label}] 내보내기 완료 ({target}): 레시피 {} · 노트 {} · 기물 {} · 원두 {} · 로스터리 {}",
                                            counts.recipes,
                                            counts.cupping_notes,
                                            counts.equipment,
                                            counts.beans,
                                            counts.roasteries
                                        ),
                                        false,
                                    ));
                                }
                                Ok(SaveJsonOutcome::Cancelled) => {
                                    on_notify
                                        .run(("DB 내보내기가 취소되었습니다.".to_string(), false));
                                }
                                Err(err) => on_notify.run((err, true)),
                            }
                        }
                        Err(err) => on_notify.run((format!("JSON 직렬화 실패: {err}"), true)),
                    }
                }
                Err(err) => on_notify.run((err, true)),
            }
            let _ = db_exporting.try_set(false);
        });
    };

    let on_import_file_change = move |_ev: leptos::ev::Event| {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            use wasm_bindgen::closure::Closure;

            let _ = import_error.try_set(None);
            let _ = pending_import.try_set(None);
            let _ = import_filename.try_set(None);

            let Some(input) = import_file_ref.get() else {
                return;
            };
            let Some(files) = input.files() else {
                return;
            };
            let Some(file) = files.get(0) else {
                return;
            };
            let fname = file.name();
            let _ = import_filename.try_set(Some(fname));

            let Ok(reader) = web_sys::FileReader::new() else {
                let _ =
                    import_error.try_set(Some("FileReader를 초기화할 수 없습니다.".to_string()));
                return;
            };
            let reader_for_load = reader.clone();
            let on_load = Closure::once_into_js(move |_: web_sys::Event| {
                let text = reader_for_load
                    .result()
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default();
                match serde_json::from_str::<SyncSnapshot>(&text) {
                    Ok(snapshot) => match snapshot.validate_schema_and_entities() {
                        Ok(()) => {
                            let _ = pending_import.try_set(Some(snapshot));
                            let _ = import_error.try_set(None);
                        }
                        Err(err) => {
                            let _ = pending_import.try_set(None);
                            let _ =
                                import_error.try_set(Some(format!("백업 파일 검증 실패: {err}")));
                        }
                    },
                    Err(err) => {
                        let _ = pending_import.try_set(None);
                        let _ = import_error.try_set(Some(format!(
                            "올바른 CofeStory JSON 백업이 아닙니다: {err}"
                        )));
                    }
                }
            });
            reader.set_onload(Some(on_load.as_ref().unchecked_ref()));
            if let Err(err) = reader.read_as_text(&file) {
                let _ = import_error.try_set(Some(format!("파일 읽기 실패: {err:?}")));
            }
        }
    };

    let execute_import = move |mode: DbImportMode| {
        if db_importing.get_untracked() {
            return;
        }
        let Some(snapshot) = pending_import.get_untracked() else {
            on_notify.run((
                "먼저 유효한 백업 JSON 파일을 선택해 주세요.".to_string(),
                true,
            ));
            return;
        };
        let client = api.get_untracked();
        let target_label = client.mode().label();
        db_importing.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .import_database(&DbImportRequest { mode, snapshot })
                .await;
            let _ = db_importing.try_set(false);
            match res {
                Ok(dto) => {
                    let msg = format!(
                        "[{target_label}] {} 완료: 레시피 {} · 노트 {} · 기물 {} · 원두 {} · 로스터리 {}",
                        dto.mode.label_ko(),
                        dto.counts.recipes,
                        dto.counts.cupping_notes,
                        dto.counts.equipment,
                        dto.counts.beans,
                        dto.counts.roasteries
                    );
                    let _ = last_import.try_set(Some(dto));
                    clear_import_selection();
                    load_overview();
                    on_mode_changed.run(());
                    on_notify.run((msg, false));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_click_import = move |_| {
        if pending_import.get_untracked().is_none() || db_importing.get_untracked() {
            return;
        }
        let mode = import_mode.get_untracked();
        if mode == DbImportMode::Replace {
            let target_label = api.get_untracked().mode().label();
            set_replace_confirm_title.set("데이터베이스 전체 덮어쓰기".to_string());
            set_replace_confirm_message.set(format!(
                "현재 연결된 대상 [{target_label}]의 기존 데이터(레시피·브루잉 노트·기물·원두·로스터리)를 모두 삭제하고 선택한 백업 파일로 복원합니다. (로컬 동기화 설정과 보안 자격 증명은 유지됩니다.) 계속하시겠습니까?"
            ));
            set_replace_confirm_open.set(true);
        } else {
            execute_import(DbImportMode::Merge);
        }
    };

    let on_confirm_replace = Callback::new(move |()| {
        set_replace_confirm_open.set(false);
        execute_import(DbImportMode::Replace);
    });

    let on_cancel_replace = Callback::new(move |()| {
        set_replace_confirm_open.set(false);
    });

    let open_override_dialog = move |_| {
        override_ack.set(false);
        if let Some(el) = override_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dlg: &web_sys::HtmlDialogElement = &el;
                if !dlg.open() {
                    let _ = dlg.show_modal();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
    };

    let close_override_dialog = move || {
        if let Some(el) = override_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dlg: &web_sys::HtmlDialogElement = &el;
                if dlg.open() {
                    dlg.close();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
        override_ack.set(false);
    };

    let set_theme = move |pref: &'static str| {
        theme.set(pref.to_string());
        apply_theme_preference(pref);
    };

    let save_remote_url = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        write_remote_url(&remote_url.get_untracked());
        api.set(ApiClient::from_stored_config());
        on_notify.run(("연결 모드를 갱신했습니다.".to_string(), false));
        on_mode_changed.run(());
    };

    let on_change_trigger_mode = move |next_mode: SyncTriggerMode| {
        trigger_mode.set(next_mode);
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            let req = UpdateSyncSettingsRequest {
                trigger_mode: Some(next_mode),
                active_provider: None,
                backend_config: None,
            };
            match client.update_sync_settings(&req).await {
                Ok(ov) => {
                    let _ = sync_overview.try_set(Some(ov));
                    on_notify.run((
                        format!("동기화 시점을 '{}'으로 설정했습니다.", next_mode.label_ko()),
                        false,
                    ));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_save_google_creds = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if g_busy.get_untracked() {
            return;
        }
        let cid = g_client_id.get_untracked();
        let csec = g_client_secret.get_untracked();
        if cid.trim().is_empty() || csec.trim().is_empty() {
            on_notify.run((
                "Client ID와 Client Secret을 모두 입력해 주세요.".to_string(),
                true,
            ));
            return;
        }
        let client = api.get_untracked();
        g_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .save_google_credentials(&SaveGoogleCredentialsRequest {
                    client_id: cid,
                    client_secret: csec,
                })
                .await;
            let _ = g_busy.try_set(false);
            match res {
                Ok(_) => {
                    // Scrub write-only secret input immediately after storing in OS vault.
                    let _ = g_client_secret.try_set(String::new());
                    let _ = g_client_id.try_set(String::new());
                    load_overview();
                    on_notify.run((
                        "Google OAuth 자격 증명을 보안 저장소에 저장했습니다.".to_string(),
                        false,
                    ));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_delete_google_creds = move |_| {
        if g_busy.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        g_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client.delete_google_credentials().await;
            let _ = g_busy.try_set(false);
            match res {
                Ok(_) => {
                    load_overview();
                    on_notify.run((
                        "저장된 Google OAuth 자격 증명을 삭제했습니다.".to_string(),
                        false,
                    ));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_connect_google = move |_| {
        if g_connecting.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        g_connecting.set(true);
        on_notify.run((
            "기본 웹 브라우저에서 Google 로그인 및 drive.appdata 권한 동의를 완료해 주세요."
                .to_string(),
            false,
        ));
        leptos::task::spawn_local(async move {
            let res = client.connect_google_drive().await;
            let _ = g_connecting.try_set(false);
            match res {
                Ok(ov) => {
                    let _ = sync_overview.try_set(Some(ov));
                    on_notify.run((
                        "Google Drive(drive.appdata) 연결이 완료되었습니다.".to_string(),
                        false,
                    ));
                }
                Err(err) => {
                    load_overview();
                    on_notify.run((err, true));
                }
            }
        });
    };

    let on_disconnect_google = move |_| {
        if g_busy.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        g_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client.disconnect_google_drive().await;
            let _ = g_busy.try_set(false);
            match res {
                Ok(ov) => {
                    let _ = sync_overview.try_set(Some(ov));
                    on_notify.run(("Google Drive 연결을 해제했습니다.".to_string(), false));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_sync_google_now = move |_| {
        if syncing.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        syncing.set(true);
        leptos::task::spawn_local(async move {
            let res = client.run_configured_sync().await;
            let _ = syncing.try_set(false);
            match res {
                Ok(dto) => {
                    let msg = format!(
                        "동기화 완료: 레시피 {}건 (원격 {}, 로컬 {}), 노트 {}건 (원격 {}, 로컬 {})",
                        dto.report.recipes_total,
                        dto.report.recipes_updated_from_remote,
                        dto.report.recipes_updated_from_local,
                        dto.report.notes_total,
                        dto.report.notes_updated_from_remote,
                        dto.report.notes_updated_from_local
                    );
                    let _ = last_sync.try_set(Some(dto));
                    load_overview();
                    on_notify.run((msg, false));
                    on_mode_changed.run(());
                }
                Err(err) => {
                    load_overview();
                    on_notify.run((err, true));
                }
            }
        });
    };

    let on_confirm_quota_override = move |_| {
        if override_busy.get_untracked() || !override_ack.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        override_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .approve_quota_override(&QuotaOverrideRequest {
                    acknowledged_cost_warning: true,
                })
                .await;
            let _ = override_busy.try_set(false);
            match res {
                Ok(ov) => {
                    let _ = sync_overview.try_set(Some(ov));
                    close_override_dialog();
                    on_notify.run((
                        "경고 확인이 완료되어 오늘 동기화를 다시 활성화했습니다.".to_string(),
                        false,
                    ));
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let run_sync = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if syncing.get_untracked() {
            return;
        }
        let root_val = root.get_untracked();
        let config = match provider.get_untracked().as_str() {
            "webdav" => CloudBackendConfig::WebDav {
                endpoint: endpoint.get_untracked(),
                root: root_val,
                username: non_empty(username.get_untracked()),
                password: non_empty(password.get_untracked()),
            },
            "one_drive" => CloudBackendConfig::OneDrive {
                root: root_val,
                access_token: access_token.get_untracked(),
            },
            "dropbox" => CloudBackendConfig::Dropbox {
                root: root_val,
                access_token: access_token.get_untracked(),
            },
            _ => CloudBackendConfig::LocalFs { root: root_val },
        };

        let client = api.get_untracked();
        syncing.set(true);
        leptos::task::spawn_local(async move {
            let res = client.run_sync(&config).await;
            let _ = syncing.try_set(false);
            match res {
                Ok(dto) => {
                    let msg = format!(
                        "동기화 완료: 레시피 {}건 (원격 {}, 로컬 {}), 노트 {}건 (원격 {}, 로컬 {})",
                        dto.report.recipes_total,
                        dto.report.recipes_updated_from_remote,
                        dto.report.recipes_updated_from_local,
                        dto.report.notes_total,
                        dto.report.notes_updated_from_remote,
                        dto.report.notes_updated_from_local
                    );
                    let _ = last_sync.try_set(Some(dto));
                    load_overview();
                    on_notify.run((msg, false));
                    on_mode_changed.run(());
                }
                Err(err) => {
                    load_overview();
                    on_notify.run((err, true));
                }
            }
        });
    };

    view! {
        <section class="stack">
            <div class="page-header">
                <div>
                    <h1>"설정 및 클라우드 동기화"</h1>
                    <p>"테마, 실행 모드(로컬 / 원격 NAS), 동기화 시점, 할당량 보호, Google Drive(drive.appdata) 연동을 관리합니다."</p>
                </div>
            </div>

            <div class="card stack">
                <h2 class="card-title">"브루잉 노트 기본 평가 기준"</h2>
                <fieldset class="roast-fieldset">
                    <legend>"새 브루잉 노트 작성 시 기본 선택할 맛 평가 기준"</legend>
                    <div class="radio-group">
                        {[
                            (
                                ScoreSystem::Standard,
                                "기존 점수 체계 (아로마·산미·단맛·쓴맛·바디감 1~5점 + 종합 100점)",
                            ),
                            (
                                ScoreSystem::Coe,
                                "CoE 맛 평가 기준 (8항목 0~8점 + 기본 36점 자동 계산)",
                            ),
                        ]
                        .into_iter()
                        .map(|(sys, label)| {
                            let id = format!("score-sys-{}", sys.as_str());
                            view! {
                                <label class="radio-option" for=id.clone()>
                                    <input
                                        id=id.clone()
                                        type="radio"
                                        name="default_score_system"
                                        value=sys.as_str()
                                        prop:checked=move || default_score_system.get() == sys
                                        on:change=move |_| {
                                            default_score_system.set(sys);
                                            write_default_score_system(sys);
                                            on_notify.run((
                                                format!("기본 평가 기준을 '{}'으로 설정했습니다.", sys.label_ko()),
                                                false,
                                            ));
                                        }
                                    />
                                    <span>{label}</span>
                                </label>
                            }
                        })
                        .collect_view()}
                    </div>
                </fieldset>
            </div>

            <div class="card stack">
                <h2 class="card-title">"화면 테마"</h2>
                <fieldset class="roast-fieldset">
                    <legend>"색상 모드 (color-scheme)"</legend>
                    <div class="radio-group">
                        {[("system", "시스템 설정 따르기"), ("light", "라이트 모드"), ("dark", "다크 모드")]
                            .into_iter()
                            .map(|(val, label)| {
                                let id = format!("theme-{val}");
                                view! {
                                    <label class="radio-option" for=id.clone()>
                                        <input
                                            id=id.clone()
                                            type="radio"
                                            name="theme_pref"
                                            value=val
                                            prop:checked=move || theme.get() == val
                                            on:change=move |_| set_theme(val)
                                        />
                                        <span>{label}</span>
                                    </label>
                                }
                            })
                            .collect_view()}
                    </div>
                </fieldset>
            </div>

            <form class="card stack" autocomplete="off" on:submit=save_remote_url>
                <div class="row-between">
                    <h2 class="card-title">"실행 모드 / 원격 NAS 서버"</h2>
                    <span class="mode-pill">{move || api.get().mode().label()}</span>
                </div>
                {move || health.get().map(|h| {
                    let mode_label = match h.mode.as_str() {
                        "tauri" => "로컬 앱 (Tauri)",
                        "web" => "웹 서버 + API (web)",
                        "api" => "앱 전용 API 서버 (api)",
                        other => other,
                    };
                    view! {
                        <p class="card-meta" style="margin: 0;">
                            {format!("연결됨: {} v{} ({mode_label})", h.service, h.version)}
                        </p>
                    }
                })}
                <div class="field">
                    <label for="remote-nas-url">"원격 CofeStory 서버 주소 (선택)"</label>
                    <span class="hint">"비워두면 기본 모드(웹 상대 경로 또는 Tauri 로컬 SQLite)로 동작합니다."</span>
                    <input
                        id="remote-nas-url"
                        type="url"
                        autocomplete="off"
                        placeholder="예: http://192.168.0.10:3000"
                        prop:value=move || remote_url.get()
                        on:input=move |ev| remote_url.set(event_target_value(&ev))
                    />
                </div>
                <div class="row">
                    <button type="submit" class="btn btn-primary">"연결 적용"</button>
                    <button
                        type="button"
                        class="btn"
                        on:click=move |_| {
                            remote_url.set(String::new());
                            write_remote_url("");
                            api.set(ApiClient::from_stored_config());
                            on_notify.run(("기본 모드로 복귀했습니다.".to_string(), false));
                            on_mode_changed.run(());
                        }
                    >
                        "기본 모드로 초기화"
                    </button>
                </div>
            </form>

            // Portable Database Export / Import (follows active execution mode)
            <div class="card stack">
                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                    <h2 class="card-title">"데이터베이스 내보내기 / 가져오기 (Import / Export)"</h2>
                    <span id="db-target-mode-pill" class="mode-pill">
                        {move || format!("현재 대상: {}", api.get().mode().label())}
                    </span>
                </div>

                <p class="card-meta" style="margin: 0;">
                    "현재 실행 모드(로컬 앱 / 웹 서버 / 원격 NAS)의 전체 데이터(레시피, 커피 노트, 기물, 원두·원본 이미지, 로스터리, 삭제 이력)를 원하는 저장 위치를 선택해 JSON 백업 파일로 내보내거나 가져옵니다. 동기화 설정 및 보안 자격 증명은 파일에 포함되거나 덮어쓰이지 않습니다."
                </p>

                <div class="metric-strip" aria-label="현재 연결된 데이터베이스 현황">
                    {move || {
                        let c = db_counts.get();
                        view! {
                            <span class="metric-chip">{format!("레시피 {}", c.recipes)}</span>
                            <span class="metric-chip">{format!("커피 노트 {}", c.cupping_notes)}</span>
                            <span class="metric-chip">{format!("기물 {}", c.equipment)}</span>
                            <span class="metric-chip">{format!("원두 {}", c.beans)}</span>
                            <span class="metric-chip">{format!("로스터리 {}", c.roasteries)}</span>
                        }
                    }}
                </div>

                <div class="row" style="flex-wrap: wrap;">
                    <button
                        id="btn-db-export"
                        type="button"
                        class="btn btn-primary"
                        disabled=move || db_exporting.get()
                        on:click=on_export_db
                    >
                        {move || if db_exporting.get() { "내보내는 중..." } else { "현재 DB 내보내기 (JSON)" }}
                    </button>
                </div>

                <div class="sub-panel stack" style="gap: 0.75rem;">
                    <strong>"백업 파일 가져오기"</strong>
                    <fieldset class="roast-fieldset">
                        <legend>"가져오기 방식"</legend>
                        <div class="radio-group">
                            {DbImportMode::all()
                                .into_iter()
                                .map(|mode| {
                                    let id = format!("db-import-mode-{}", mode.as_str());
                                    view! {
                                        <label class="radio-option" for=id.clone()>
                                            <input
                                                id=id.clone()
                                                type="radio"
                                                name="db_import_mode"
                                                value=mode.as_str()
                                                prop:checked=move || import_mode.get() == mode
                                                on:change=move |_| import_mode.set(mode)
                                            />
                                            <span>{mode.label_ko()}</span>
                                        </label>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </fieldset>

                    <div class="field">
                        <label for="db-import-file">"JSON 백업 파일 선택"</label>
                        <div class="file-input-row">
                            <input
                                node_ref=import_file_ref
                                id="db-import-file"
                                type="file"
                                accept=".json,application/json"
                                on:change=on_import_file_change
                            />
                        </div>
                    </div>

                    {move || import_error.get().map(|err| view! {
                        <div class="status-banner error" role="alert">
                            <span>{err}</span>
                        </div>
                    })}

                    {move || pending_import.get().map(|snap| {
                        let counts = snap.counts();
                        let fname = import_filename.get().unwrap_or_else(|| "backup.json".to_string());
                        view! {
                            <div id="db-import-preview" class="db-import-preview stack" style="gap: 0.45rem;">
                                <div class="row-between" style="flex-wrap: wrap; gap: 0.4rem;">
                                    <strong>{format!("미리보기: {fname}")}</strong>
                                    <span class="hint">{format!("내보낸 시각 {} (스키마 v{})", snap.exported_at.format("%Y-%m-%d %H:%M UTC"), snap.schema_version)}</span>
                                </div>
                                <div class="metric-strip">
                                    <span class="metric-chip positive">{format!("레시피 {}", counts.recipes)}</span>
                                    <span class="metric-chip positive">{format!("커피 노트 {}", counts.cupping_notes)}</span>
                                    <span class="metric-chip">{format!("기물 {}", counts.equipment)}</span>
                                    <span class="metric-chip">{format!("원두 {}", counts.beans)}</span>
                                    <span class="metric-chip">{format!("로스터리 {}", counts.roasteries)}</span>
                                    {(counts.tombstones > 0).then(|| view! {
                                        <span class="metric-chip warn">{format!("삭제 이력 {}", counts.tombstones)}</span>
                                    })}
                                </div>
                            </div>
                        }
                    })}

                    <div class="row" style="flex-wrap: wrap;">
                        <button
                            id="btn-db-import"
                            type="button"
                            class=move || if import_mode.get() == DbImportMode::Replace { "btn btn-danger" } else { "btn btn-primary" }
                            disabled=move || pending_import.get().is_none() || db_importing.get()
                            on:click=on_click_import
                        >
                            {move || if db_importing.get() { "가져오는 중..." } else { "가져오기 실행" }}
                        </button>
                        <Show when=move || import_filename.get().is_some() || pending_import.get().is_some() || import_error.get().is_some()>
                            <button
                                type="button"
                                class="btn btn-sm"
                                disabled=move || db_importing.get()
                                on:click=move |_| clear_import_selection()
                            >
                                "선택 해제"
                            </button>
                        </Show>
                    </div>

                    {move || last_import.get().map(|dto| view! {
                        <div role="status" class="status-banner success">
                            <span>
                                {format!(
                                    "최근 가져오기 ({}, {}) · 레시피 {} · 노트 {} · 기물 {} · 원두 {} · 로스터리 {}",
                                    dto.mode.label_ko(),
                                    dto.imported_at.format("%Y-%m-%d %H:%M:%S UTC"),
                                    dto.counts.recipes,
                                    dto.counts.cupping_notes,
                                    dto.counts.equipment,
                                    dto.counts.beans,
                                    dto.counts.roasteries
                                )}
                            </span>
                        </div>
                    })}
                </div>
            </div>

            // Sync Trigger Mode & Quota Guard
            <div class="card stack">
                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                    <h2 class="card-title">"동기화 시점 및 할당량 보호"</h2>
                    {move || sync_overview.get().and_then(|ov| ov.settings.last_synced_at).map(|dt| view! {
                        <span class="metric-chip positive">
                            {format!("최근 동기화 {}", dt.format("%Y-%m-%d %H:%M UTC"))}
                        </span>
                    })}
                </div>

                <fieldset class="roast-fieldset">
                    <legend>"클라우드 동기화 시점"</legend>
                    <div class="radio-group">
                        {SyncTriggerMode::all()
                            .into_iter()
                            .map(|mode| {
                                let id = format!("sync-mode-{}", mode.as_str());
                                view! {
                                    <label class="radio-option" for=id.clone()>
                                        <input
                                            id=id.clone()
                                            type="radio"
                                            name="sync_trigger_mode"
                                            value=mode.as_str()
                                            prop:checked=move || trigger_mode.get() == mode
                                            on:change=move |_| on_change_trigger_mode(mode)
                                        />
                                        <span>{mode.label_ko()}</span>
                                    </label>
                                }
                            })
                            .collect_view()}
                    </div>
                </fieldset>

                {move || sync_overview.get().map(|ov| {
                    if ov.quota_blocked_today {
                        let status_code = ov.settings.quota.last_error_status.unwrap_or(429);
                        let err_msg = ov
                            .settings
                            .quota
                            .last_error_message
                            .unwrap_or_else(|| "API 호출 할당량 또는 요청 한도 초과".to_string());
                        view! {
                            <div class="quota-warning-banner stack" role="alert">
                                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                                    <strong>{format!("오늘({}) 동기화가 일시 중지되었습니다 (HTTP {status_code})", ov.today_date)}</strong>
                                    <span class="metric-chip warn">"할당량 보호 중"</span>
                                </div>
                                <p style="margin: 0; font-size: 0.9rem;">
                                    {format!("사유: {err_msg}. 과금 및 반복 오류 방지를 위해 내일까지 자동·수동 동기화가 중단됩니다.")}
                                </p>
                                <div>
                                    <button
                                        id="btn-open-quota-override"
                                        type="button"
                                        class="btn btn-danger btn-sm"
                                        on:click=open_override_dialog
                                    >
                                        "경고 확인 후 오늘 동기화 다시 켜기"
                                    </button>
                                </div>
                            </div>
                        }.into_any()
                    } else if ov.quota_override_active_today {
                        view! {
                            <div class="status-banner success" role="status">
                                <span>
                                    {format!(
                                        "오늘({}) 할당량 초과 경고를 확인하여 동기화가 강제로 재활성화되어 있습니다. (자정 이후 자동 초기화)",
                                        ov.today_date
                                    )}
                                </span>
                            </div>
                        }.into_any()
                    } else {
                        view! { <span style="display: none;"></span> }.into_any()
                    }
                })}
            </div>

            // Google Drive (drive.appdata) Secure OAuth Loopback Card
            <div class="card stack sync-status-card">
                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                    <h2 class="card-title">"Google Drive 동기화 (drive.appdata 전용)"</h2>
                    {move || match sync_overview.get().map(|ov| ov.google_drive) {
                        Some(gd) if gd.connected => view! {
                            <span class="metric-chip positive">"연결됨"</span>
                        }.into_any(),
                        Some(gd) if gd.configured => view! {
                            <span class="metric-chip warn">"자격 증명 저장됨 · 로그인 필요"</span>
                        }.into_any(),
                        _ => view! {
                            <span class="metric-chip">"미연결"</span>
                        }.into_any(),
                    }}
                </div>

                <div class="security-badge-strip">
                    <span class="metric-chip positive">"최소 권한: drive.appdata 전용"</span>
                    {move || sync_overview.get().map(|ov| view! {
                        <span class="metric-chip">
                            {format!("보안 저장소: {}", ov.google_drive.secret_storage_backend)}
                        </span>
                    })}
                    {move || sync_overview.get().and_then(|ov| ov.google_drive.client_id_masked).map(|masked| view! {
                        <span class="metric-chip">{format!("Client ID: {masked}")}</span>
                    })}
                    {move || sync_overview.get().filter(|ov| ov.google_drive.from_env).map(|_| view! {
                        <span class="metric-chip">"환경변수 자격 증명 사용 중"</span>
                    })}
                </div>

                <p class="card-meta" style="margin: 0;">
                    "개인 Google Cloud OAuth Client ID/Secret으로 본인 드라이브의 앱 전용 숨김 폴더(appDataFolder)에만 저장하며, client_secret과 토큰은 SQLite에 평문 저장하지 않고 OS 보안 저장소(또는 AES-256-GCM 암호화 볼트)에 보관합니다."
                </p>

                <div class="row" style="flex-wrap: wrap;">
                    <button
                        id="btn-google-connect"
                        type="button"
                        class="btn btn-primary"
                        disabled=move || {
                            g_connecting.get()
                                || !sync_overview.get().is_some_and(|ov| ov.google_drive.configured)
                        }
                        on:click=on_connect_google
                    >
                        {move || if g_connecting.get() { "브라우저 인증 대기 중..." } else { "Google Drive 동기화 연결" }}
                    </button>
                    <button
                        id="btn-google-sync-now"
                        type="button"
                        class="btn"
                        disabled=move || {
                            syncing.get()
                                || !sync_overview.get().is_some_and(|ov| ov.google_drive.connected)
                        }
                        on:click=on_sync_google_now
                    >
                        {move || if syncing.get() { "동기화 중..." } else { "지금 Google Drive 동기화" }}
                    </button>
                    <Show when=move || sync_overview.get().is_some_and(|ov| ov.google_drive.connected)>
                        <button
                            type="button"
                            class="btn btn-danger"
                            disabled=move || g_busy.get()
                            on:click=on_disconnect_google
                        >
                            "연결 해제"
                        </button>
                    </Show>
                </div>

                <form class="sub-panel stack" autocomplete="off" on:submit=on_save_google_creds>
                    <strong>"개인 Google OAuth 자격 증명 (쓰기 전용)"</strong>
                    <span class="hint">"입력한 Client Secret은 저장 즉시 화면에서 비워지며 다시 조회·전송되지 않습니다."</span>
                    <div class="form-grid-2">
                        <div class="field">
                            <label for="google-client-id">"Client ID"</label>
                            <input
                                id="google-client-id"
                                type="text"
                                autocomplete="off"
                                autocapitalize="none"
                                spellcheck="false"
                                placeholder="xxxx.apps.googleusercontent.com"
                                prop:value=move || g_client_id.get()
                                on:input=move |ev| g_client_id.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="google-client-secret">"Client Secret"</label>
                            <input
                                id="google-client-secret"
                                type="password"
                                autocomplete="new-password"
                                placeholder="보안 저장소에 암호화 저장됨"
                                prop:value=move || g_client_secret.get()
                                on:input=move |ev| g_client_secret.set(event_target_value(&ev))
                            />
                        </div>
                    </div>
                    <div class="row" style="flex-wrap: wrap;">
                        <button type="submit" class="btn btn-sm" disabled=move || g_busy.get()>
                            "자격 증명 저장"
                        </button>
                        <Show when=move || sync_overview.get().is_some_and(|ov| ov.google_drive.has_client_secret && !ov.google_drive.from_env)>
                            <button
                                type="button"
                                class="btn btn-sm btn-danger"
                                disabled=move || g_busy.get()
                                on:click=on_delete_google_creds
                            >
                                "자격 증명 삭제"
                            </button>
                        </Show>
                    </div>
                </form>

                <details class="detail-disclosure">
                    <summary>"Google Cloud Console 설정 및 배포 전 필독 안내 (7일 만료 방지)"</summary>
                    <div class="detail-disclosure-body stack" style="gap: 0.5rem; font-size: 0.9rem;">
                        <ol style="margin: 0; padding-inline-start: 1.25rem; display: flex; flex-direction: column; gap: 0.35rem;">
                            <li>"Google Cloud Console에서 Google Drive API를 사용 설정합니다."</li>
                            <li>"OAuth 동의 화면에서 범위로 오직 .../auth/drive.appdata 만 추가합니다."</li>
                            <li>"사용자 인증 정보 → OAuth 클라이언트 ID 만들기 → 애플리케이션 유형을 '데스크톱 앱(Desktop app)'으로 선택해 Client ID / Client Secret을 발급받습니다."</li>
                            <li>
                                <strong>"배포 시 필수 확인 (7일 만료 방지): "</strong>
                                "OAuth 동의 화면의 게시 상태를 '테스트(Testing)'로 두면 발급된 Refresh Token이 7일마다 만료됩니다. 실제 사용 전 반드시 '프로덕션(In production)'으로 전환하세요."
                            </li>
                            <li>"루프백 인증은 임시 로컬 포트(http://127.0.0.1:자동포트/oauth2/callback)를 자동 할당해 코드를 수신한 뒤 즉시 종료하며, 다음 실행부터는 refresh_token으로 백그라운드에서 조용히 갱신합니다."</li>
                        </ol>
                    </div>
                </details>
            </div>

            // Other OpenDAL Backends (Local FS / WebDAV / OneDrive / Dropbox)
            <details class="detail-disclosure">
                <summary>"기타 클라우드 / 로컬 경로 동기화 (Apache OpenDAL: Local FS / WebDAV / OneDrive / Dropbox)"</summary>
                <div class="detail-disclosure-body">
                    <form class="stack" autocomplete="off" on:submit=run_sync>
                        <p class="card-meta" style="margin: 0;">
                            "지정한 저장소의 /CofeStoryData/snapshot.json과 로컬 SQLite를 양방향 LWW(Last-Write-Wins) 방식으로 병합합니다."
                        </p>

                        <div class="form-grid">
                            <div class="field">
                                <label for="sync-provider">"저장소 백엔드"</label>
                                <select
                                    id="sync-provider"
                                    prop:value=move || provider.get()
                                    on:change=move |ev| provider.set(event_target_value(&ev))
                                >
                                    <option value="local_fs" prop:selected=move || provider.get() == "local_fs">"Local FS (로컬/마운트 경로)"</option>
                                    <option value="webdav" prop:selected=move || provider.get() == "webdav">"WebDAV (NAS 연동)"</option>
                                    <option value="one_drive" prop:selected=move || provider.get() == "one_drive">"OneDrive"</option>
                                    <option value="dropbox" prop:selected=move || provider.get() == "dropbox">"Dropbox"</option>
                                </select>
                            </div>
                            <div class="field">
                                <label for="sync-root">"루트 경로 *"</label>
                                <input
                                    id="sync-root"
                                    type="text"
                                    autocomplete="off"
                                    required
                                    placeholder="예: /data/sync 또는 /"
                                    prop:value=move || root.get()
                                    on:input=move |ev| root.set(event_target_value(&ev))
                                />
                            </div>
                        </div>

                        <Show when=move || provider.get() == "webdav">
                            <div class="form-grid">
                                <div class="field">
                                    <label for="sync-endpoint">"WebDAV 엔드포인트 URL *"</label>
                                    <input
                                        id="sync-endpoint"
                                        type="url"
                                        autocomplete="off"
                                        placeholder="https://dav.example.com/"
                                        prop:value=move || endpoint.get()
                                        on:input=move |ev| endpoint.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field">
                                    <label for="sync-user">"사용자 이름"</label>
                                    <input
                                        id="sync-user"
                                        type="text"
                                        autocomplete="off"
                                        prop:value=move || username.get()
                                        on:input=move |ev| username.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field">
                                    <label for="sync-pass">"비밀번호"</label>
                                    <input
                                        id="sync-pass"
                                        type="password"
                                        autocomplete="new-password"
                                        prop:value=move || password.get()
                                        on:input=move |ev| password.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>
                        </Show>

                        <Show when=move || matches!(provider.get().as_str(), "one_drive" | "dropbox")>
                            <div class="field">
                                <label for="sync-token">"OAuth2 Access Token *"</label>
                                <span class="hint">"입력한 토큰은 보안 저장소에 보관되며 SQLite에 저장되지 않습니다."</span>
                                <input
                                    id="sync-token"
                                    type="password"
                                    autocomplete="new-password"
                                    prop:value=move || access_token.get()
                                    on:input=move |ev| access_token.set(event_target_value(&ev))
                                />
                            </div>
                        </Show>

                        <div class="row">
                            <button type="submit" class="btn btn-primary" disabled=move || syncing.get()>
                                {move || if syncing.get() { "동기화 중..." } else { "지금 동기화" }}
                            </button>
                        </div>

                        {move || last_sync.get().map(|dto| view! {
                            <div role="status" class="status-banner success">
                                <span>
                                    {format!(
                                        "최근 동기화 ({}) · 레시피 {}건 / 노트 {}건 병합됨",
                                        dto.synced_at.format("%Y-%m-%d %H:%M:%S UTC"),
                                        dto.report.recipes_total,
                                        dto.report.notes_total
                                    )}
                                </span>
                            </div>
                        })}
                    </form>
                </div>
            </details>

            // AI Integration & Official App MCP/OpenAPI Card
            <div class="card stack">
                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                    <h2 class="card-title">"AI 연동 및 어시스턴트 (Claude · Gemini · ChatGPT)"</h2>
                    {move || ai_config.get().map(|cfg| view! {
                        <span class="mode-pill">{format!("보안 저장소: {}", cfg.secret_storage_backend)}</span>
                    })}
                </div>
                <p class="card-meta" style="margin: 0;">
                    "구독 중인 Claude/Gemini/ChatGPT 공식 앱과 MCP·OpenAPI로 연결하거나, API 키를 등록해 앱 내 '유틸 → AI 어시스턴트' 탭에서 바로 대화하며 레시피·원두·기물을 등록할 수 있습니다."
                </p>

                // In-app API key configuration
                <form
                    class="sub-panel stack"
                    style="gap: 0.75rem;"
                    autocomplete="off"
                    on:submit=move |ev: leptos::ev::SubmitEvent| {
                        ev.prevent_default();
                        if ai_busy.get_untracked() {
                            return;
                        }
                        let client = api.get_untracked();
                        let p = ai_provider.get_untracked();
                        let m = non_empty(ai_model.get_untracked());
                        let k = non_empty(ai_api_key.get_untracked());
                        ai_busy.set(true);
                        leptos::task::spawn_local(async move {
                            let res = client
                                .update_ai_config(&UpdateAiConfigRequest {
                                    active_provider: p,
                                    model: m,
                                    api_key: k,
                                    key_provider: Some(p),
                                })
                                .await;
                            let _ = ai_busy.try_set(false);
                            match res {
                                Ok(cfg) => {
                                    let _ = ai_api_key.try_set(String::new());
                                    let _ = ai_model.try_set(cfg.model.clone());
                                    let _ = ai_config.try_set(Some(cfg));
                                    on_notify.run(("AI 설정 및 API 키를 보안 저장소에 저장했습니다.".to_string(), false));
                                }
                                Err(err) => on_notify.run((err, true)),
                            }
                        });
                    }
                >
                    <div class="row-between" style="flex-wrap: wrap; gap: 0.45rem;">
                        <strong>"1. 앱 내 AI 어시스턴트 (API 키 사용)"</strong>
                        <div class="metric-strip">
                            {move || ai_config.get().map(|cfg| view! {
                                <span class=if cfg.has_anthropic_key { "metric-chip positive" } else { "metric-chip" }>
                                    {if cfg.has_anthropic_key { "Claude 키 등록됨" } else { "Claude 미등록" }}
                                </span>
                                <span class=if cfg.has_gemini_key { "metric-chip positive" } else { "metric-chip" }>
                                    {if cfg.has_gemini_key { "Gemini 키 등록됨" } else { "Gemini 미등록" }}
                                </span>
                                <span class=if cfg.has_openai_key { "metric-chip positive" } else { "metric-chip" }>
                                    {if cfg.has_openai_key { "ChatGPT 키 등록됨" } else { "ChatGPT 미등록" }}
                                </span>
                            })}
                        </div>
                    </div>

                    <div class="form-grid-2">
                        <div class="field">
                            <label for="ai-provider-select">"기본 AI 제공자"</label>
                            <select
                                id="ai-provider-select"
                                prop:value=move || ai_provider.get().as_str()
                                on:change=move |ev| {
                                    if let Ok(p) = event_target_value(&ev).parse::<AiProvider>() {
                                        ai_provider.set(p);
                                        ai_model.set(p.default_model().to_string());
                                    }
                                }
                            >
                                {AiProvider::all().into_iter().map(|p| view! {
                                    <option value=p.as_str() prop:selected=move || ai_provider.get() == p>
                                        {p.label()}
                                    </option>
                                }).collect_view()}
                            </select>
                        </div>
                        <div class="field">
                            <label for="ai-model-input">"모델명 (선택)"</label>
                            <input
                                id="ai-model-input"
                                type="text"
                                autocomplete="off"
                                prop:value=move || ai_model.get()
                                on:input=move |ev| ai_model.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field field-full">
                            <label for="ai-api-key-input">"API 키 (Write-only · SQLite 미저장)"</label>
                            <input
                                id="ai-api-key-input"
                                type="password"
                                autocomplete="new-password"
                                placeholder="비워두면 기존 저장된 키를 유지합니다."
                                prop:value=move || ai_api_key.get()
                                on:input=move |ev| ai_api_key.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    <div class="row" style="flex-wrap: wrap;">
                        <button id="btn-ai-save" type="submit" class="btn btn-primary btn-sm" disabled=move || ai_busy.get()>
                            {move || if ai_busy.get() { "저장 중..." } else { "AI 설정 저장" }}
                        </button>
                        <button
                            type="button"
                            class="btn btn-danger btn-sm"
                            disabled=move || {
                                ai_busy.get() || !ai_config.get().is_some_and(|c| c.has_key_for(ai_provider.get()))
                            }
                            on:click=move |_| {
                                let client = api.get_untracked();
                                let p = ai_provider.get_untracked();
                                ai_busy.set(true);
                                leptos::task::spawn_local(async move {
                                    let res = client.delete_ai_key(p).await;
                                    let _ = ai_busy.try_set(false);
                                    match res {
                                        Ok(cfg) => {
                                            let _ = ai_config.try_set(Some(cfg));
                                            on_notify.run((format!("{} API 키를 삭제했습니다.", p.label()), false));
                                        }
                                        Err(err) => on_notify.run((err, true)),
                                    }
                                });
                            }
                        >
                            "선택 제공자 키 삭제"
                        </button>
                    </div>
                </form>

                // Official subscribed apps integration (MCP + OpenAPI)
                <div class="sub-panel stack" style="gap: 0.7rem;">
                    <div class="row-between" style="flex-wrap: wrap; gap: 0.4rem;">
                        <strong>"2. 공식 구독 앱 연동 (MCP / OpenAPI)"</strong>
                        {move || copy_feedback.get().map(|msg| view! {
                            <span role="status" class="metric-chip positive">{msg}</span>
                        })}
                    </div>
                    <p class="hint" style="margin: 0;">
                        "원격 MCP 엔드포인트는 반드시 HTTPS여야 합니다. 외부 네트워크 노출 시 서버 자체 TLS(COFESTORY_TLS_CERT_PATH / COFESTORY_TLS_KEY_PATH) 또는 리버스 프록시(Caddy·Nginx·Cloudflare Tunnel, X-Forwarded-Proto: https)와 COFESTORY_API_TOKEN을 함께 설정하세요."
                    </p>

                    <form
                        class="copy-snippet-box"
                        autocomplete="off"
                        on:submit=move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            if mcp_url_saving.get_untracked() {
                                return;
                            }
                            let raw = mcp_public_url_input.get_untracked();
                            let normalized = match normalize_https_remote_origin(&raw) {
                                Ok(u) => u,
                                Err(err) => {
                                    on_notify.run((err, true));
                                    return;
                                }
                            };
                            let mut prefs = user_prefs.get_untracked();
                            prefs.remote_mcp_url = Some(normalized.clone());
                            let client = api.get_untracked();
                            mcp_url_saving.set(true);
                            leptos::task::spawn_local(async move {
                                let res = client.save_user_preferences(&prefs).await;
                                let _ = mcp_url_saving.try_set(false);
                                match res {
                                    Ok(saved) => {
                                        let _ = mcp_public_url_input.try_set(normalized);
                                        let _ = user_prefs.try_set(saved);
                                        on_notify.run(("원격 MCP HTTPS 주소를 저장했습니다.".to_string(), false));
                                    }
                                    Err(err) => on_notify.run((err, true)),
                                }
                            });
                        }
                    >
                        <label class="copy-snippet-label" for="mcp-public-https-url">
                            "원격 공개 HTTPS 주소 (https:// 필수)"
                        </label>
                        <div class="row" style="flex-wrap: wrap; gap: 0.45rem; align-items: stretch;">
                            <input
                                id="mcp-public-https-url"
                                type="url"
                                style="flex: 1 1 220px; min-width: 0; width: auto;"
                                autocomplete="off"
                                placeholder="https://coffee.example.com"
                                prop:value=move || mcp_public_url_input.get()
                                on:input=move |ev| mcp_public_url_input.set(event_target_value(&ev))
                            />
                            <button
                                id="btn-save-mcp-https-url"
                                type="submit"
                                class="btn btn-primary btn-sm"
                                disabled=move || mcp_url_saving.get()
                            >
                                "저장"
                            </button>
                            <Show when=move || user_prefs.get().remote_mcp_url.is_some()>
                                <button
                                    id="btn-clear-mcp-https-url"
                                    type="button"
                                    class="btn btn-sm"
                                    disabled=move || mcp_url_saving.get()
                                    on:click=move |_| {
                                        let mut prefs = user_prefs.get_untracked();
                                        prefs.remote_mcp_url = None;
                                        let client = api.get_untracked();
                                        mcp_url_saving.set(true);
                                        leptos::task::spawn_local(async move {
                                            let res = client.save_user_preferences(&prefs).await;
                                            let _ = mcp_url_saving.try_set(false);
                                            match res {
                                                Ok(saved) => {
                                                    let _ = mcp_public_url_input.try_set(String::new());
                                                    let _ = user_prefs.try_set(saved);
                                                    on_notify.run(("원격 MCP HTTPS 주소를 초기화했습니다.".to_string(), false));
                                                }
                                                Err(err) => on_notify.run((err, true)),
                                            }
                                        });
                                    }
                                >
                                    "초기화"
                                </button>
                            </Show>
                        </div>
                    </form>

                    {move || {
                        let saved_url = user_prefs.get().remote_mcp_url;
                        let (origin, needs_https_hint) =
                            derive_https_remote_origin(&api.get(), saved_url.as_deref());
                        let mcp_json = serde_json::json!({
                            "mcpServers": {
                                "cofestory": {
                                    "command": "cofestory-server",
                                    "args": ["--mcp"],
                                    "env": {
                                        "COFESTORY_DB_PATH": "./data/cofestory.db"
                                    }
                                }
                            }
                        });
                        let mcp_json_str = serde_json::to_string_pretty(&mcp_json).unwrap_or_default();
                        let mcp_url = format!("{origin}/mcp");
                        let openapi_url = format!("{origin}/api/openapi.json");
                        let j_copy = mcp_json_str.clone();
                        let m_copy = mcp_url.clone();
                        let o_copy = openapi_url.clone();

                        view! {
                            <div class="copy-snippet-box">
                                <div class="row-between" style="gap: 0.5rem;">
                                    <span class="copy-snippet-label">"Claude Desktop / Gemini CLI 로컬 MCP 설정 (stdio)"</span>
                                    <button
                                        type="button"
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            let txt = j_copy.clone();
                                            leptos::task::spawn_local(async move {
                                                match copy_text_to_clipboard(&txt).await {
                                                    Ok(()) => {
                                                        let _ = copy_feedback.try_set(Some("MCP JSON 복사됨".to_string()));
                                                        on_notify.run(("로컬 MCP 설정 JSON을 복사했습니다.".to_string(), false));
                                                    }
                                                    Err(err) => on_notify.run((err, true)),
                                                }
                                            });
                                        }
                                    >
                                        "복사"
                                    </button>
                                </div>
                                <pre class="copy-snippet-pre"><code>{mcp_json_str}</code></pre>
                            </div>

                            <div class="copy-snippet-box">
                                <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap;">
                                    <div class="row" style="gap: 0.4rem; align-items: center; flex-wrap: wrap;">
                                        <span class="copy-snippet-label">"원격 MCP 엔드포인트 (Streamable HTTP)"</span>
                                        <span class="metric-chip positive">"HTTPS 필수"</span>
                                    </div>
                                    <button
                                        type="button"
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            let txt = m_copy.clone();
                                            leptos::task::spawn_local(async move {
                                                match copy_text_to_clipboard(&txt).await {
                                                    Ok(()) => {
                                                        let _ = copy_feedback.try_set(Some("MCP URL 복사됨".to_string()));
                                                        on_notify.run(("원격 MCP URL을 복사했습니다.".to_string(), false));
                                                    }
                                                    Err(err) => on_notify.run((err, true)),
                                                }
                                            });
                                        }
                                    >
                                        "복사"
                                    </button>
                                </div>
                                <code id="remote-mcp-url-value" class="copy-snippet-inline">{mcp_url}</code>
                                {needs_https_hint.then(|| view! {
                                    <span class="hint-warn">
                                        "현재 로컬/HTTP 접속 중입니다. 위 입력란에 실제 HTTPS 도메인을 저장하고, 서버 TLS 또는 HTTPS 리버스 프록시를 통해 연결하세요."
                                    </span>
                                })}
                            </div>

                            <div class="copy-snippet-box">
                                <div class="row-between" style="gap: 0.5rem; flex-wrap: wrap;">
                                    <div class="row" style="gap: 0.4rem; align-items: center; flex-wrap: wrap;">
                                        <span class="copy-snippet-label">"ChatGPT Custom GPT Actions (OpenAPI 3.1 URL)"</span>
                                        <span class="metric-chip positive">"HTTPS 필수"</span>
                                    </div>
                                    <button
                                        type="button"
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            let txt = o_copy.clone();
                                            leptos::task::spawn_local(async move {
                                                match copy_text_to_clipboard(&txt).await {
                                                    Ok(()) => {
                                                        let _ = copy_feedback.try_set(Some("OpenAPI URL 복사됨".to_string()));
                                                        on_notify.run(("OpenAPI 스펙 URL을 복사했습니다.".to_string(), false));
                                                    }
                                                    Err(err) => on_notify.run((err, true)),
                                                }
                                            });
                                        }
                                    >
                                        "복사"
                                    </button>
                                </div>
                                <code id="openapi-url-value" class="copy-snippet-inline">{openapi_url}</code>
                            </div>
                        }
                    }}
                </div>
            </div>

            // Quota Override Warning Native Dialog
            <dialog
                node_ref=override_dialog_ref
                class="confirm-dialog quota-override-dialog"
                aria-labelledby="quota-override-title"
                on:click=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        use wasm_bindgen::JsCast;
                        if let Some(target) = ev.target()
                            && let Some(dlg) = override_dialog_ref.get()
                        {
                            let dlg_el: &web_sys::Element = dlg.as_ref();
                            if target.dyn_ref::<web_sys::Element>() == Some(dlg_el) {
                                close_override_dialog();
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
                on:close=move |_| override_ack.set(false)
            >
                <h2 id="quota-override-title" class="card-title" style="margin: 0;">
                    "할당량 초과 경고 — 오늘 동기화 강제 재개"
                </h2>
                <p style="margin: 0;">
                    "Google Drive API에서 403(Quota exceeded) 또는 429(Too Many Requests) 오류가 발생해 오늘 동기화가 일시 중지되었습니다. 유료 과금을 감수하더라도 오늘 동기화를 다시 켜면 Google Cloud 계정에 추가 비용이 발생하거나 요청이 계속 거부될 수 있습니다."
                </p>
                <label class="checkbox-inline" for="quota-override-ack">
                    <input
                        id="quota-override-ack"
                        type="checkbox"
                        class="checkbox-custom"
                        prop:checked=move || override_ack.get()
                        on:change=move |ev| override_ack.set(event_target_checked(&ev))
                    />
                    <span>"비용 발생 가능성을 이해했으며 오늘 동기화를 다시 활성화합니다."</span>
                </label>
                <div class="dialog-actions">
                    <button type="button" class="btn btn-sm" on:click=move |_| close_override_dialog()>
                        "취소"
                    </button>
                    <button
                        id="btn-confirm-quota-override"
                        type="button"
                        class="btn btn-danger btn-sm"
                        disabled=move || !override_ack.get() || override_busy.get()
                        on:click=on_confirm_quota_override
                    >
                        {move || if override_busy.get() { "처리 중..." } else { "동의하고 다시 켜기" }}
                    </button>
                </div>
            </dialog>

            <ConfirmDialog
                open=replace_confirm_open
                title=replace_confirm_title
                message=replace_confirm_message
                confirm_label="전체 덮어쓰기 실행"
                on_confirm=on_confirm_replace
                on_cancel=on_cancel_replace
            />
        </section>
    }
}

fn non_empty(raw: String) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
