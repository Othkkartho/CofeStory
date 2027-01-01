use cofestory_core::{
    CloudBackendConfig, DbImportMode, DbImportRequest, DbImportResultDto, DbSnapshotCounts,
    HealthStatus, QuotaOverrideRequest, SaveGoogleCredentialsRequest, ScoreSystem, SyncOverviewDto,
    SyncResultDto, SyncSettings, SyncSnapshot, SyncTriggerMode, UpdateSyncSettingsRequest,
    UserPreferences,
};
use leptos::prelude::*;

use crate::api::{
    ApiClient, SaveJsonOutcome, apply_theme_preference, read_theme_preference, save_json_file,
    write_default_score_system,
};
use crate::components::ai_settings::AiSettingsSection;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::info_tip::InfoTip;

#[cfg(target_arch = "wasm32")]
const LAST_SECTION_STORAGE_KEY: &str = "cofestory_settings_section";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum SettingsSection {
    #[default]
    General,
    Sync,
    Backup,
    Ai,
}

impl SettingsSection {
    const ALL: [Self; 4] = [Self::General, Self::Sync, Self::Backup, Self::Ai];

    const fn label(self) -> &'static str {
        match self {
            Self::General => "일반",
            Self::Sync => "동기화",
            Self::Backup => "백업",
            Self::Ai => "AI 연동",
        }
    }

    const fn tab_id(self) -> &'static str {
        match self {
            Self::General => "settings-tab-general",
            Self::Sync => "settings-tab-sync",
            Self::Backup => "settings-tab-backup",
            Self::Ai => "settings-tab-ai",
        }
    }

    const fn panel_id(self) -> &'static str {
        match self {
            Self::General => "settings-panel-general",
            Self::Sync => "settings-panel-sync",
            Self::Backup => "settings-panel-backup",
            Self::Ai => "settings-panel-ai",
        }
    }
}

/// Restores the section last viewed in this browser session.
fn read_last_section() -> SettingsSection {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.session_storage().ok().flatten())
            .and_then(|s| s.get_item(LAST_SECTION_STORAGE_KEY).ok().flatten())
            .and_then(|id| {
                SettingsSection::ALL
                    .into_iter()
                    .find(|section| section.tab_id() == id)
            })
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        SettingsSection::default()
    }
}

fn write_last_section(section: SettingsSection) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) {
            let _ = storage.set_item(LAST_SECTION_STORAGE_KEY, section.tab_id());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = section;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum SyncProvider {
    #[default]
    GoogleDrive,
    LocalFs,
    WebDav,
    OneDrive,
    Dropbox,
}

impl SyncProvider {
    const ALL: [Self; 5] = [
        Self::GoogleDrive,
        Self::LocalFs,
        Self::WebDav,
        Self::OneDrive,
        Self::Dropbox,
    ];

    /// Identifier matching `SyncSettings::active_provider`.
    const fn as_str(self) -> &'static str {
        match self {
            Self::GoogleDrive => "google_drive",
            Self::LocalFs => "local_fs",
            Self::WebDav => "webdav",
            Self::OneDrive => "one_drive",
            Self::Dropbox => "dropbox",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::GoogleDrive => "Google Drive",
            Self::LocalFs => "로컬 경로 (Local FS)",
            Self::WebDav => "WebDAV",
            Self::OneDrive => "OneDrive",
            Self::Dropbox => "Dropbox",
        }
    }

    const fn uses_access_token(self) -> bool {
        matches!(self, Self::OneDrive | Self::Dropbox)
    }

    fn from_active(active: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| Some(p.as_str()) == active)
            .unwrap_or_default()
    }
}

const fn trigger_mode_label(mode: SyncTriggerMode) -> &'static str {
    match mode {
        SyncTriggerMode::Manual => "수동",
        SyncTriggerMode::OnSave => "저장 시",
        SyncTriggerMode::OnExit => "종료 시",
    }
}

/// Persisted non-secret backend config, if a non-Google provider is the active sync target.
fn saved_backend_config(settings: &SyncSettings) -> Option<CloudBackendConfig> {
    if settings.active_provider.as_deref() == Some(SyncProvider::GoogleDrive.as_str()) {
        return None;
    }
    serde_json::from_str(settings.backend_config_json.as_deref()?).ok()
}

fn sync_result_message(dto: &SyncResultDto) -> String {
    format!(
        "동기화 완료: 레시피 {}건 (원격 {}, 로컬 {}), 노트 {}건 (원격 {}, 로컬 {})",
        dto.report.recipes_total,
        dto.report.recipes_updated_from_remote,
        dto.report.recipes_updated_from_local,
        dto.report.notes_total,
        dto.report.notes_updated_from_remote,
        dto.report.notes_updated_from_local
    )
}

fn radio_option(
    name: &'static str,
    value: &'static str,
    label: &'static str,
    checked: Signal<bool>,
    on_select: Callback<()>,
) -> impl IntoView {
    view! {
        <label class="radio-option">
            <input
                id=format!("{name}-{value}")
                type="radio"
                name=name
                value=value
                prop:checked=move || checked.get()
                on:change=move |_| on_select.run(())
            />
            <span>{label}</span>
        </label>
    }
}

#[component]
pub fn SettingsView(
    api: RwSignal<ApiClient>,
    health: RwSignal<Option<HealthStatus>>,
    db_counts: Signal<DbSnapshotCounts>,
    default_score_system: RwSignal<ScoreSystem>,
    user_prefs: RwSignal<UserPreferences>,
    on_open_ai_assistant: Callback<()>,
    on_open_manual: Callback<()>,
    on_replay_tutorial: Callback<()>,
    on_mode_changed: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let theme = RwSignal::new(read_theme_preference());
    let active_section = RwSignal::new(read_last_section());
    let archive_saving = RwSignal::new(false);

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

    let provider = RwSignal::new(SyncProvider::default());
    let provider_restored = StoredValue::new(false);
    let root = RwSignal::new("/".to_string());
    let endpoint = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let access_token = RwSignal::new(String::new());
    let syncing = RwSignal::new(false);
    let last_sync = RwSignal::new(Option::<SyncResultDto>::None);

    // Pre-selects the saved provider and its non-secret fields once, so later reloads
    // never overwrite what the user is editing.
    let restore_provider = move |settings: &SyncSettings| {
        if provider_restored.try_get_value() != Some(false) {
            return;
        }
        provider_restored.set_value(true);
        provider.set(SyncProvider::from_active(
            settings.active_provider.as_deref(),
        ));
        match saved_backend_config(settings) {
            Some(CloudBackendConfig::WebDav {
                endpoint: saved_endpoint,
                root: saved_root,
                username: saved_username,
                ..
            }) => {
                endpoint.set(saved_endpoint);
                root.set(saved_root);
                username.set(saved_username.unwrap_or_default());
            }
            Some(
                CloudBackendConfig::LocalFs { root: saved_root }
                | CloudBackendConfig::OneDrive {
                    root: saved_root, ..
                }
                | CloudBackendConfig::Dropbox {
                    root: saved_root, ..
                },
            ) => root.set(saved_root),
            Some(CloudBackendConfig::GoogleDrive { .. }) | None => {}
        }
    };

    let load_overview = move || {
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            match client.get_sync_overview().await {
                Ok(ov) => {
                    restore_provider(&ov.settings);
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
                                            "내보내기 완료 ({target}): 레시피 {} · 노트 {} · 기물 {} · 원두 {} · 로스터리 {}",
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
                                            "내보내기 완료 ({target}): 레시피 {} · 노트 {} · 기물 {} · 원두 {} · 로스터리 {}",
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
        db_importing.set(true);
        leptos::task::spawn_local(async move {
            let res = client
                .import_database(&DbImportRequest { mode, snapshot })
                .await;
            let _ = db_importing.try_set(false);
            match res {
                Ok(dto) => {
                    let msg = format!(
                        "{} 완료: 레시피 {} · 노트 {} · 기물 {} · 원두 {} · 로스터리 {}",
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
            set_replace_confirm_title.set("데이터베이스 전체 덮어쓰기".to_string());
            set_replace_confirm_message.set(
                "기존 데이터(레시피·브루잉 노트·기물·원두·로스터리)를 모두 삭제하고 선택한 백업 파일로 복원합니다. 동기화 설정과 보안 자격 증명은 유지됩니다. 계속하시겠습니까?"
                    .to_string(),
            );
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

    let on_toggle_bean_archive = move |ev: leptos::ev::Event| {
        let enabled = event_target_checked(&ev);
        let mut prefs = user_prefs.get_untracked();
        prefs.bean_archive_numbering = enabled;
        user_prefs.set(prefs.clone());
        archive_saving.set(true);
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            let res = client.save_user_preferences(&prefs).await;
            let _ = archive_saving.try_set(false);
            if let Err(err) = res {
                let _ = user_prefs.try_update(|p| p.bean_archive_numbering = !enabled);
                on_notify.run((format!("번호 아카이빙 설정 저장 실패: {err}"), true));
            }
        });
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
                        format!(
                            "동기화 시점을 '{}'(으)로 설정했습니다.",
                            trigger_mode_label(next_mode)
                        ),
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

    // `None` syncs the saved provider, letting the backend reuse its stored secret.
    let start_sync = move |config: Option<CloudBackendConfig>| {
        if syncing.get_untracked() {
            return;
        }
        let client = api.get_untracked();
        syncing.set(true);
        leptos::task::spawn_local(async move {
            let res = match &config {
                Some(config) => client.run_sync(config).await,
                None => client.run_configured_sync().await,
            };
            let _ = syncing.try_set(false);
            load_overview();
            match res {
                Ok(dto) => {
                    let msg = sync_result_message(&dto);
                    let _ = last_sync.try_set(Some(dto));
                    on_notify.run((msg, false));
                    on_mode_changed.run(());
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    // Names Google Drive explicitly so another saved provider is never synced by mistake.
    let on_sync_google_now = move |_| {
        start_sync(Some(CloudBackendConfig::GoogleDrive {
            root: String::new(),
            access_token: String::new(),
        }));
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
        let root = root.get_untracked();
        let config = match provider.get_untracked() {
            SyncProvider::GoogleDrive => return,
            SyncProvider::LocalFs => CloudBackendConfig::LocalFs { root },
            SyncProvider::WebDav => CloudBackendConfig::WebDav {
                endpoint: endpoint.get_untracked(),
                root,
                username: non_empty(username.get_untracked()),
                password: non_empty(password.get_untracked()),
            },
            SyncProvider::OneDrive => CloudBackendConfig::OneDrive {
                root,
                access_token: access_token.get_untracked(),
            },
            SyncProvider::Dropbox => CloudBackendConfig::Dropbox {
                root,
                access_token: access_token.get_untracked(),
            },
        };
        let saved = sync_overview
            .get_untracked()
            .and_then(|ov| saved_backend_config(&ov.settings));
        // Saved configs carry no secrets, so equality means the secret field was left blank.
        start_sync((saved.as_ref() != Some(&config)).then_some(config));
    };

    view! {
        <section class="stack">
            <div class="page-header" style="margin-block-end: 0;">
                <div>
                    <h1>"설정"</h1>
                </div>
                {move || health.get().map(|h| view! {
                    <span class="mode-pill">{format!("CofeStory v{}", h.version)}</span>
                })}
            </div>

            <div
                class="ai-segmented-tabs settings-tabs"
                style="grid-template-columns: repeat(4, minmax(0, 1fr));"
                role="tablist"
                aria-label="설정 구역"
            >
                {SettingsSection::ALL
                    .into_iter()
                    .map(|section| {
                        let is_active = move || active_section.get() == section;
                        view! {
                            <button
                                id=section.tab_id()
                                type="button"
                                role="tab"
                                class=move || if is_active() { "ai-seg-tab active" } else { "ai-seg-tab" }
                                style="padding-inline: 0.25rem;"
                                aria-selected=move || if is_active() { "true" } else { "false" }
                                aria-controls=section.panel_id()
                                on:click=move |_| {
                                    active_section.set(section);
                                    write_last_section(section);
                                }
                            >
                                {section.label()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            // Panels stay mounted so unsaved input and one-time values survive tab switches.
            <div
                id=SettingsSection::General.panel_id()
                role="tabpanel"
                aria-labelledby=SettingsSection::General.tab_id()
                hidden=move || active_section.get() != SettingsSection::General
            >
                <div class="stack">
                    <div class="card stack">
                        <h2 class="card-title">"화면 · 평가 기본값"</h2>
                        <div class="form-grid-2">
                            <fieldset class="roast-fieldset">
                                <legend>"화면 테마"</legend>
                                <div class="radio-group">
                                    {[("system", "시스템"), ("light", "라이트"), ("dark", "다크")]
                                        .into_iter()
                                        .map(|(val, label)| radio_option(
                                            "theme_pref",
                                            val,
                                            label,
                                            Signal::derive(move || theme.get() == val),
                                            Callback::new(move |()| set_theme(val)),
                                        ))
                                        .collect_view()}
                                </div>
                            </fieldset>
                            <fieldset class="roast-fieldset">
                                <legend>
                                    <span class="row" style="gap: 0.35rem;">
                                        "기본 평가 기준"
                                        <InfoTip
                                            id="tip-score-system"
                                            label="평가 기준 설명"
                                            text="새 브루잉 노트의 기본값입니다. 기존: 아로마·산미·단맛·쓴맛·바디감 1~5점 + 종합 100점. CoE: 8항목 0~8점 + 기본 36점 자동 계산."
                                        />
                                    </span>
                                </legend>
                                <div class="radio-group">
                                    {[(ScoreSystem::Standard, "기존 (100점)"), (ScoreSystem::Coe, "CoE")]
                                        .into_iter()
                                        .map(|(sys, label)| radio_option(
                                            "default_score_system",
                                            sys.as_str(),
                                            label,
                                            Signal::derive(move || default_score_system.get() == sys),
                                            Callback::new(move |()| {
                                                default_score_system.set(sys);
                                                write_default_score_system(sys);
                                                on_notify.run((
                                                    format!("기본 평가 기준을 '{label}'(으)로 설정했습니다."),
                                                    false,
                                                ));
                                            }),
                                        ))
                                        .collect_view()}
                                </div>
                            </fieldset>
                        </div>
                    </div>

                    <div class="card row-between" style="flex-wrap: nowrap;">
                        <div class="row" style="gap: 0.35rem;">
                            <h2 class="card-title">"원두 번호 아카이빙"</h2>
                            <InfoTip
                                id="tip-settings-bean-archive"
                                label="원두 번호 아카이빙 설명"
                                text="원두 등록 시 #1, #2... 자동 부여. 삭제해도 번호를 재사용하지 않으며, 끄면 숨기고 새 원두에 번호를 부여하지 않습니다."
                            />
                        </div>
                        <label class="ai-toggle-switch" aria-label="원두 번호 아카이빙">
                            <input
                                id="settings-bean-archive-toggle"
                                type="checkbox"
                                role="switch"
                                disabled=move || archive_saving.get()
                                prop:checked=move || user_prefs.get().bean_archive_numbering
                                on:change=on_toggle_bean_archive
                            />
                            <span class="ai-toggle-track"></span>
                        </label>
                    </div>

                    <div class="card stack">
                        <h2 class="card-title">"도움말 · 튜토리얼"</h2>
                        <div class="row">
                            <button
                                id="btn-settings-manual"
                                type="button"
                                class="btn"
                                style="flex: 1 1 160px;"
                                on:click=move |_| on_open_manual.run(())
                            >
                                "사용 매뉴얼 보기"
                            </button>
                            <button
                                id="btn-settings-tutorial"
                                type="button"
                                class="btn"
                                style="flex: 1 1 160px;"
                                on:click=move |_| on_replay_tutorial.run(())
                            >
                                "튜토리얼 다시 보기"
                            </button>
                        </div>
                    </div>
                </div>
            </div>

            <div
                id=SettingsSection::Sync.panel_id()
                role="tabpanel"
                aria-labelledby=SettingsSection::Sync.tab_id()
                hidden=move || active_section.get() != SettingsSection::Sync
            >
                <div class="card stack sync-status-card">
                    <div class="row-between">
                        <h2 class="card-title">"클라우드 동기화"</h2>
                        {move || sync_overview.get().map(|ov| match ov.settings.last_synced_at {
                            Some(dt) => view! {
                                <span class="metric-chip positive">
                                    {format!("최근 동기화 {}", dt.format("%Y-%m-%d %H:%M UTC"))}
                                </span>
                            },
                            None => view! {
                                <span class="metric-chip">{"동기화 기록 없음".to_string()}</span>
                            },
                        })}
                    </div>

                    {move || sync_overview.get().map(|ov| {
                        if ov.quota_blocked_today {
                            let status_code = ov.settings.quota.last_error_status.unwrap_or(429);
                            let err_msg = ov
                                .settings
                                .quota
                                .last_error_message
                                .unwrap_or_else(|| "API 호출 할당량 또는 요청 한도 초과".to_string());
                            view! {
                                <div class="quota-warning-banner stack" style="gap: 0.5rem;" role="alert">
                                    <div class="row-between">
                                        <strong>{format!("오늘({}) 동기화 일시 중지 (HTTP {status_code})", ov.today_date)}</strong>
                                        <span class="metric-chip warn">"할당량 보호 중"</span>
                                    </div>
                                    <p style="margin: 0; font-size: 0.9rem;">
                                        {format!("사유: {err_msg}. 내일 자동으로 재개됩니다.")}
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
                                        {format!("오늘({}) 할당량 경고를 확인하고 동기화를 다시 켰습니다.", ov.today_date)}
                                    </span>
                                </div>
                            }.into_any()
                        } else {
                            ().into_any()
                        }
                    })}

                    <fieldset class="roast-fieldset">
                        <legend>"동기화 시점"</legend>
                        <div class="radio-group">
                            {SyncTriggerMode::all()
                                .into_iter()
                                .map(|mode| radio_option(
                                    "sync_trigger_mode",
                                    mode.as_str(),
                                    trigger_mode_label(mode),
                                    Signal::derive(move || trigger_mode.get() == mode),
                                    Callback::new(move |()| on_change_trigger_mode(mode)),
                                ))
                                .collect_view()}
                        </div>
                    </fieldset>

                    <fieldset class="roast-fieldset">
                        <legend>
                            <span class="row" style="gap: 0.35rem;">
                                "저장소 방식"
                                <InfoTip
                                    id="tip-sync-provider"
                                    label="저장소 방식 설명"
                                    text="로컬 데이터와 저장소를 양방향으로 병합하며 최근 수정본이 우선합니다(LWW). 연결하거나 '지금 동기화'에 성공한 저장소가 자동 동기화 대상이 됩니다."
                                />
                            </span>
                        </legend>
                        <div class="radio-group">
                            {SyncProvider::ALL
                                .into_iter()
                                .map(|p| radio_option(
                                    "sync_provider",
                                    p.as_str(),
                                    p.label(),
                                    Signal::derive(move || provider.get() == p),
                                    Callback::new(move |()| provider.set(p)),
                                ))
                                .collect_view()}
                        </div>
                    </fieldset>

                    <Show when=move || provider.get() == SyncProvider::GoogleDrive>
                        <div class="security-badge-strip">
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
                            <span class="metric-chip">"drive.appdata"</span>
                            {move || sync_overview.get().map(|ov| {
                                let gd = ov.google_drive;
                                view! {
                                    {gd.client_id_masked.map(|masked| view! {
                                        <span class="metric-chip">{format!("Client ID: {masked}")}</span>
                                    })}
                                    <span class="metric-chip">{format!("보안 저장소: {}", gd.secret_storage_backend)}</span>
                                    {gd.from_env.then(|| view! {
                                        <span class="metric-chip">"환경변수 자격 증명"</span>
                                    })}
                                }
                            })}
                        </div>

                        <div class="row">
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
                                {move || if g_connecting.get() { "브라우저 인증 대기 중..." } else { "연결" }}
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
                                {move || if syncing.get() { "동기화 중..." } else { "지금 동기화" }}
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

                        <form class="sub-panel stack" style="gap: 0.75rem;" autocomplete="off" on:submit=on_save_google_creds>
                            <div class="row" style="gap: 0.35rem;">
                                <strong>"Google OAuth 자격 증명"</strong>
                                <InfoTip
                                    id="tip-google-creds"
                                    label="Google 자격 증명 설명"
                                    text="쓰기 전용입니다. Client Secret과 토큰은 OS 보안 저장소 또는 암호화 볼트에만 보관되며, 내 드라이브의 앱 전용 숨김 폴더만 접근합니다."
                                />
                            </div>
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
                                        prop:value=move || g_client_secret.get()
                                        on:input=move |ev| g_client_secret.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>
                            <div class="row">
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
                            <summary>"Google Cloud 설정 안내"</summary>
                            <div class="detail-disclosure-body" style="font-size: 0.9rem;">
                                <ul style="margin: 0; padding-inline-start: 1.25rem; display: flex; flex-direction: column; gap: 0.35rem;">
                                    <li>"Google Cloud Console에서 Google Drive API 사용 설정"</li>
                                    <li>"OAuth 동의 화면 범위에 .../auth/drive.appdata만 추가"</li>
                                    <li>"OAuth 클라이언트 ID를 '데스크톱 앱' 유형으로 발급"</li>
                                    <li>
                                        <strong>"7일 만료 주의: "</strong>
                                        "게시 상태가 '테스트(Testing)'면 로그인이 7일마다 만료되므로 '프로덕션(In production)'으로 전환"
                                    </li>
                                </ul>
                            </div>
                        </details>
                    </Show>

                    <Show when=move || provider.get() != SyncProvider::GoogleDrive>
                        <form class="stack" autocomplete="off" on:submit=run_sync>
                            <div class="form-grid">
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
                                <Show when=move || provider.get() == SyncProvider::WebDav>
                                    <div class="field">
                                        <label for="sync-endpoint">"WebDAV 엔드포인트 URL *"</label>
                                        <input
                                            id="sync-endpoint"
                                            type="url"
                                            autocomplete="off"
                                            required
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
                                </Show>
                                <Show when=move || provider.get().uses_access_token()>
                                    <div class="field">
                                        <div class="row" style="gap: 0.35rem;">
                                            <label for="sync-token">"Access Token *"</label>
                                            <InfoTip
                                                id="tip-sync-token"
                                                label="Access Token 설명"
                                                text="OAuth2 Access Token입니다. 보안 저장소에만 보관되며 데이터베이스에는 저장되지 않습니다."
                                            />
                                        </div>
                                        <input
                                            id="sync-token"
                                            type="password"
                                            autocomplete="new-password"
                                            prop:value=move || access_token.get()
                                            on:input=move |ev| access_token.set(event_target_value(&ev))
                                        />
                                    </div>
                                </Show>
                            </div>
                            <div class="row">
                                <button
                                    id="btn-sync-now"
                                    type="submit"
                                    class="btn btn-primary"
                                    disabled=move || syncing.get()
                                >
                                    {move || if syncing.get() { "동기화 중..." } else { "지금 동기화" }}
                                </button>
                            </div>
                        </form>
                    </Show>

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
                </div>
            </div>

            <div
                id=SettingsSection::Backup.panel_id()
                role="tabpanel"
                aria-labelledby=SettingsSection::Backup.tab_id()
                hidden=move || active_section.get() != SettingsSection::Backup
            >
                <div class="card stack">
                    <div class="row" style="gap: 0.35rem;">
                        <h2 class="card-title">"데이터 백업 / 복원"</h2>
                        <InfoTip
                            id="tip-backup"
                            label="백업 범위 설명"
                            text="레시피, 브루잉 노트, 기물, 원두(이미지 포함), 로스터리, 삭제 이력이 포함됩니다. 동기화 설정과 보안 자격 증명은 제외됩니다."
                        />
                    </div>

                    <div class="metric-strip" aria-label="현재 데이터 현황">
                        {move || {
                            let c = db_counts.get();
                            view! {
                                <span class="metric-chip">{format!("레시피 {}", c.recipes)}</span>
                                <span class="metric-chip">{format!("브루잉 노트 {}", c.cupping_notes)}</span>
                                <span class="metric-chip">{format!("기물 {}", c.equipment)}</span>
                                <span class="metric-chip">{format!("원두 {}", c.beans)}</span>
                                <span class="metric-chip">{format!("로스터리 {}", c.roasteries)}</span>
                            }
                        }}
                    </div>

                    <div class="row">
                        <button
                            id="btn-db-export"
                            type="button"
                            class="btn btn-primary"
                            disabled=move || db_exporting.get()
                            on:click=on_export_db
                        >
                            {move || if db_exporting.get() { "내보내는 중..." } else { "JSON 내보내기" }}
                        </button>
                    </div>

                    <div class="sub-panel stack" style="gap: 0.75rem;">
                        <strong>"JSON 가져오기"</strong>
                        <div class="radio-group" role="radiogroup" aria-label="가져오기 방식">
                            {[(DbImportMode::Merge, "병합 (LWW)"), (DbImportMode::Replace, "전체 덮어쓰기")]
                                .into_iter()
                                .map(|(mode, label)| radio_option(
                                    "db_import_mode",
                                    mode.as_str(),
                                    label,
                                    Signal::derive(move || import_mode.get() == mode),
                                    Callback::new(move |()| import_mode.set(mode)),
                                ))
                                .collect_view()}
                        </div>

                        <div class="field">
                            <label for="db-import-file">"백업 파일"</label>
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
                                        <span class="metric-chip positive">{format!("브루잉 노트 {}", counts.cupping_notes)}</span>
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
            </div>

            <div
                id=SettingsSection::Ai.panel_id()
                role="tabpanel"
                aria-labelledby=SettingsSection::Ai.tab_id()
                hidden=move || active_section.get() != SettingsSection::Ai
            >
                <AiSettingsSection
                    api=api
                    user_prefs=user_prefs
                    on_open_ai_assistant=on_open_ai_assistant
                    on_notify=on_notify
                />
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
