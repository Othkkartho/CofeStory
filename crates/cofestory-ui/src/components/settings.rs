use cofestory_core::{CloudBackendConfig, HealthStatus, SyncResultDto};
use leptos::prelude::*;

use crate::api::{
    ApiClient, apply_theme_preference, read_remote_url, read_theme_preference, write_remote_url,
};

#[component]
pub fn SettingsView(
    api: RwSignal<ApiClient>,
    health: RwSignal<Option<HealthStatus>>,
    on_mode_changed: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let theme = RwSignal::new(read_theme_preference());
    let remote_url = RwSignal::new(read_remote_url().unwrap_or_default());

    let provider = RwSignal::new("local_fs".to_string());
    let root = RwSignal::new("/".to_string());
    let endpoint = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let access_token = RwSignal::new(String::new());
    let syncing = RwSignal::new(false);
    let last_sync = RwSignal::new(Option::<SyncResultDto>::None);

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
            "google_drive" => CloudBackendConfig::GoogleDrive {
                root: root_val,
                access_token: access_token.get_untracked(),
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
            syncing.set(false);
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
                    last_sync.set(Some(dto));
                    on_notify.run((msg, false));
                    on_mode_changed.run(());
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    view! {
        <section class="stack">
            <div class="page-header">
                <div>
                    <h1>"설정 및 클라우드 동기화"</h1>
                    <p>"테마, 실행 모드(로컬 / 원격 NAS), OpenDAL 양방향 동기화를 설정합니다."</p>
                </div>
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
                {move || health.get().map(|h| view! {
                    <p class="card-meta" style="margin: 0;">
                        {format!("연결됨: {} v{} ({})", h.service, h.version, h.mode)}
                    </p>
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

            <form class="card stack" autocomplete="off" on:submit=run_sync>
                <h2 class="card-title">"클라우드 동기화 (Apache OpenDAL LWW)"</h2>
                <p class="card-meta" style="margin: 0;">
                    "지정한 저장소의 /CofeStoryData/snapshot.json과 로컬 SQLite를 양방향 LWW(Last-Write-Wins) 방식으로 병합합니다."
                </p>

                <div class="form-grid">
                    <div class="field">
                        <label for="sync-provider">"저장소 백엔드"</label>
                        <select
                            id="sync-provider"
                            on:change=move |ev| provider.set(event_target_value(&ev))
                        >
                            <option value="local_fs" selected=move || provider.get() == "local_fs">"Local FS (로컬/마운트 경로)"</option>
                            <option value="webdav" selected=move || provider.get() == "webdav">"WebDAV (NAS 연동)"</option>
                            <option value="google_drive" selected=move || provider.get() == "google_drive">"Google Drive"</option>
                            <option value="one_drive" selected=move || provider.get() == "one_drive">"OneDrive"</option>
                            <option value="dropbox" selected=move || provider.get() == "dropbox">"Dropbox"</option>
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
                                prop:value=move || password.get()
                                on:input=move |ev| password.set(event_target_value(&ev))
                            />
                        </div>
                    </div>
                </Show>

                <Show when=move || matches!(provider.get().as_str(), "google_drive" | "one_drive" | "dropbox")>
                    <div class="field">
                        <label for="sync-token">"OAuth2 Access Token *"</label>
                        <span class="hint">"MVP 버전에서는 발급받은 액세스 토큰을 직접 입력하여 동기화합니다."</span>
                        <input
                            id="sync-token"
                            type="password"
                            autocomplete="off"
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
