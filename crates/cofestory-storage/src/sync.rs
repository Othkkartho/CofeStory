use std::sync::Arc;

use chrono::{Local, Utc};
use cofestory_core::{
    CloudBackendConfig, GoogleDriveAuthStatus, QuotaOverrideRequest, SaveGoogleCredentialsRequest,
    SyncOverviewDto, SyncResultDto, SyncSettings, SyncSnapshot, SyncTriggerMode,
    UpdateSyncSettingsRequest, merge_lww,
};
use opendal::{ErrorKind, Operator, services};
use tokio::sync::Mutex;

use crate::error::StorageError;
use crate::gdrive::{
    GoogleOAuthEndpoints, build_google_auth_status, check_quota_error,
    connect_google_drive_loopback, delete_google_credentials, disconnect_google_tokens,
    ensure_valid_access_token, sync_google_drive_appdata,
};
use crate::repository::StorageRepository;
use crate::secrets::{KEY_DROPBOX_TOKEN, KEY_ONEDRIVE_TOKEN, KEY_WEBDAV_PASSWORD, SecretStore};
use crate::sqlite::SqliteRepository;

/// Default remote snapshot path inside the configured OpenDAL root.
pub const SNAPSHOT_PATH: &str = "CofeStoryData/snapshot.json";

/// Returns the current local calendar date as `YYYY-MM-DD`.
pub fn today_local_date_str() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

/// Bidirectional LWW synchronization service backed by Apache OpenDAL.
pub struct CloudSyncService;

impl CloudSyncService {
    /// Builds an OpenDAL [`Operator`] from a [`CloudBackendConfig`].
    pub fn build_operator(config: &CloudBackendConfig) -> Result<Operator, StorageError> {
        let operator = match config {
            CloudBackendConfig::LocalFs { root } => {
                std::fs::create_dir_all(root)?;
                let builder = services::Fs::default().root(root);
                Operator::new(builder)?.finish()
            }
            CloudBackendConfig::WebDav {
                endpoint,
                root,
                username,
                password,
            } => {
                let mut builder = services::Webdav::default().endpoint(endpoint).root(root);
                if let Some(user) = username.as_deref().filter(|s| !s.is_empty()) {
                    builder = builder.username(user);
                }
                if let Some(pass) = password.as_deref().filter(|s| !s.is_empty()) {
                    builder = builder.password(pass);
                }
                Operator::new(builder)?.finish()
            }
            CloudBackendConfig::GoogleDrive { root, access_token } => {
                let builder = services::Gdrive::default()
                    .root(root)
                    .access_token(access_token);
                Operator::new(builder)?.finish()
            }
            CloudBackendConfig::OneDrive { root, access_token } => {
                let builder = services::Onedrive::default()
                    .root(root)
                    .access_token(access_token);
                Operator::new(builder)?.finish()
            }
            CloudBackendConfig::Dropbox { root, access_token } => {
                let builder = services::Dropbox::default()
                    .root(root)
                    .access_token(access_token);
                Operator::new(builder)?.finish()
            }
        };

        Ok(operator)
    }

    /// Runs a full pull -> LWW merge -> local apply -> push sync cycle.
    pub async fn sync(
        repo: &dyn StorageRepository,
        config: &CloudBackendConfig,
    ) -> Result<SyncResultDto, StorageError> {
        let op = Self::build_operator(config)?;
        let now = Utc::now();

        let remote_snapshot = match op.read(SNAPSHOT_PATH).await {
            Ok(bytes) => {
                let raw = bytes.to_vec();
                serde_json::from_slice::<SyncSnapshot>(&raw)?
            }
            Err(err) if err.kind() == ErrorKind::NotFound => SyncSnapshot::empty(now),
            Err(err) => return Err(classify_opendal_error(err)),
        };

        let local_snapshot = repo.export_snapshot().await?;
        let (mut merged, report) = merge_lww(&local_snapshot, &remote_snapshot);
        merged.exported_at = now;

        repo.apply_snapshot(&merged).await?;

        let serialized = serde_json::to_vec_pretty(&merged)?;
        op.write(SNAPSHOT_PATH, serialized)
            .await
            .map_err(classify_opendal_error)?;

        Ok(SyncResultDto {
            synced_at: now,
            remote_path: SNAPSHOT_PATH.to_string(),
            report,
        })
    }
}

fn classify_opendal_error(err: opendal::Error) -> StorageError {
    let msg = err.to_string();
    let lower = msg.to_ascii_lowercase();
    if err.kind() == ErrorKind::RateLimited
        || lower.contains("429")
        || lower.contains("too many requests")
    {
        return StorageError::QuotaExceeded {
            status: 429,
            message: msg,
        };
    }
    if lower.contains("403")
        && (lower.contains("quota")
            || lower.contains("rate limit")
            || lower.contains("ratelimit")
            || lower.contains("limitexceeded"))
    {
        return StorageError::QuotaExceeded {
            status: 403,
            message: msg,
        };
    }
    let _ = check_quota_error(reqwest::StatusCode::OK, "");
    StorageError::from(err)
}

/// High-level sync coordinator managing trigger modes, daily 403/429 quota guard,
/// explicit cost-warning override, secret vault storage, and Google Drive `drive.appdata` OAuth.
#[derive(Clone)]
pub struct SyncManager {
    repo: Arc<SqliteRepository>,
    secrets: Arc<dyn SecretStore>,
    endpoints: GoogleOAuthEndpoints,
    sync_lock: Arc<Mutex<()>>,
}

impl SyncManager {
    pub fn new(
        repo: Arc<SqliteRepository>,
        secrets: Arc<dyn SecretStore>,
        endpoints: GoogleOAuthEndpoints,
    ) -> Self {
        Self {
            repo,
            secrets,
            endpoints,
            sync_lock: Arc::new(Mutex::new(())),
        }
    }

    pub async fn overview(&self) -> Result<SyncOverviewDto, StorageError> {
        self.overview_for_date(&today_local_date_str()).await
    }

    pub async fn overview_for_date(&self, today: &str) -> Result<SyncOverviewDto, StorageError> {
        let mut settings = self.repo.load_sync_settings().await?;
        let before = settings.quota.clone();
        settings.quota.clear_stale_dates(today);
        if settings.quota != before {
            settings.updated_at = Utc::now();
            self.repo.save_sync_settings(&settings).await?;
        }
        let google_drive = build_google_auth_status(self.secrets.as_ref());
        let quota_blocked_today = settings.quota.is_blocked_for_date(today);
        let quota_override_active_today = settings.quota.is_override_active_for_date(today);

        Ok(SyncOverviewDto {
            settings,
            google_drive,
            today_date: today.to_string(),
            quota_blocked_today,
            quota_override_active_today,
        })
    }

    pub async fn update_settings(
        &self,
        req: UpdateSyncSettingsRequest,
    ) -> Result<SyncOverviewDto, StorageError> {
        let mut settings = self.repo.load_sync_settings().await?;
        if let Some(mode) = req.trigger_mode {
            settings.trigger_mode = mode;
        }
        if let Some(provider_opt) = req.active_provider {
            settings.active_provider = provider_opt
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty());
        }
        if let Some(config_opt) = req.backend_config {
            match config_opt {
                Some(cfg) => {
                    let sanitized = self.strip_and_store_config_secrets(&cfg)?;
                    settings.active_provider = Some(provider_name(&sanitized).to_string());
                    settings.backend_config_json = Some(serde_json::to_string(&sanitized)?);
                }
                None => {
                    settings.backend_config_json = None;
                }
            }
        }
        settings.updated_at = Utc::now();
        self.repo.save_sync_settings(&settings).await?;
        self.overview().await
    }

    pub async fn save_google_credentials(
        &self,
        req: SaveGoogleCredentialsRequest,
    ) -> Result<GoogleDriveAuthStatus, StorageError> {
        save_google_credentials_and_clear_stale(self.secrets.as_ref(), &req)?;
        Ok(build_google_auth_status(self.secrets.as_ref()))
    }

    pub async fn delete_google_credentials(&self) -> Result<GoogleDriveAuthStatus, StorageError> {
        delete_google_credentials(self.secrets.as_ref())?;
        let mut settings = self.repo.load_sync_settings().await?;
        if settings.active_provider.as_deref() == Some("google_drive") {
            settings.active_provider = None;
            settings.updated_at = Utc::now();
            self.repo.save_sync_settings(&settings).await?;
        }
        Ok(build_google_auth_status(self.secrets.as_ref()))
    }

    pub async fn connect_google_drive(
        &self,
        open_browser: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<SyncOverviewDto, StorageError> {
        let _status =
            connect_google_drive_loopback(self.secrets.as_ref(), &self.endpoints, open_browser)
                .await?;
        let mut settings = self.repo.load_sync_settings().await?;
        settings.active_provider = Some("google_drive".to_string());
        settings.backend_config_json = None;
        settings.last_sync_error = None;
        settings.updated_at = Utc::now();
        self.repo.save_sync_settings(&settings).await?;
        self.overview().await
    }

    pub async fn disconnect_google_drive(&self) -> Result<SyncOverviewDto, StorageError> {
        disconnect_google_tokens(self.secrets.as_ref())?;
        let mut settings = self.repo.load_sync_settings().await?;
        if settings.active_provider.as_deref() == Some("google_drive") {
            settings.active_provider = None;
            settings.updated_at = Utc::now();
            self.repo.save_sync_settings(&settings).await?;
        }
        self.overview().await
    }

    pub async fn approve_quota_override(
        &self,
        req: QuotaOverrideRequest,
    ) -> Result<SyncOverviewDto, StorageError> {
        self.approve_quota_override_for_date(req, &today_local_date_str())
            .await
    }

    pub async fn approve_quota_override_for_date(
        &self,
        req: QuotaOverrideRequest,
        today: &str,
    ) -> Result<SyncOverviewDto, StorageError> {
        if !req.acknowledged_cost_warning {
            return Err(StorageError::QuotaOverrideNotAcknowledged);
        }
        let mut settings = self.repo.load_sync_settings().await?;
        settings.quota.clear_stale_dates(today);
        settings.quota.approve_override_for_date(today);
        settings.last_sync_error = None;
        settings.updated_at = Utc::now();
        self.repo.save_sync_settings(&settings).await?;
        self.overview_for_date(today).await
    }

    /// Runs a sync using an explicit backend configuration (persisting non-secret config as active).
    pub async fn sync_with_config(
        &self,
        config: &CloudBackendConfig,
    ) -> Result<SyncResultDto, StorageError> {
        let today = today_local_date_str();
        self.sync_with_config_for_date(config, &today).await
    }

    pub async fn sync_with_config_for_date(
        &self,
        config: &CloudBackendConfig,
        today: &str,
    ) -> Result<SyncResultDto, StorageError> {
        let _guard = self.sync_lock.lock().await;
        let mut settings = self.ensure_quota_allowed(today).await?;

        let result = match config {
            CloudBackendConfig::GoogleDrive { .. } => {
                // If connected via personal OAuth loopback flow, always use drive.appdata REST API.
                let auth = build_google_auth_status(self.secrets.as_ref());
                if auth.connected {
                    sync_google_drive_appdata(
                        self.repo.as_ref(),
                        self.secrets.as_ref(),
                        &self.endpoints,
                    )
                    .await
                } else {
                    CloudSyncService::sync(self.repo.as_ref(), config).await
                }
            }
            _ => CloudSyncService::sync(self.repo.as_ref(), config).await,
        };

        self.finalize_sync_result(&mut settings, result, Some(config), today)
            .await
    }

    /// Runs sync using the currently configured active provider (Google Drive `drive.appdata` or OpenDAL).
    pub async fn sync_configured(&self) -> Result<SyncResultDto, StorageError> {
        self.sync_configured_for_date(&today_local_date_str()).await
    }

    pub async fn sync_configured_for_date(
        &self,
        today: &str,
    ) -> Result<SyncResultDto, StorageError> {
        let _guard = self.sync_lock.lock().await;
        let mut settings = self.ensure_quota_allowed(today).await?;

        let provider = settings.active_provider.as_deref();
        let result = if provider == Some("google_drive") {
            sync_google_drive_appdata(self.repo.as_ref(), self.secrets.as_ref(), &self.endpoints)
                .await
        } else if let Some(ref raw) = settings.backend_config_json {
            let mut cfg: CloudBackendConfig = serde_json::from_str(raw)?;
            self.hydrate_config_secrets(&mut cfg)?;
            CloudSyncService::sync(self.repo.as_ref(), &cfg).await
        } else if build_google_auth_status(self.secrets.as_ref()).connected {
            settings.active_provider = Some("google_drive".to_string());
            sync_google_drive_appdata(self.repo.as_ref(), self.secrets.as_ref(), &self.endpoints)
                .await
        } else {
            return Err(StorageError::OAuthNotConnected);
        };

        self.finalize_sync_result(&mut settings, result, None, today)
            .await
    }

    /// Silently refreshes an expired Google OAuth access token in the background on app launch.
    pub async fn warm_google_token_in_background(&self) {
        let today = today_local_date_str();
        let Ok(settings) = self.repo.load_sync_settings().await else {
            return;
        };
        if settings.quota.is_blocked_for_date(&today) {
            return;
        }
        let status = build_google_auth_status(self.secrets.as_ref());
        if !status.configured || !status.connected {
            return;
        }
        if let Err(StorageError::QuotaExceeded {
            status: code,
            message,
        }) = ensure_valid_access_token(self.secrets.as_ref(), &self.endpoints, false).await
        {
            let mut s = settings;
            s.quota.record_quota_exceeded(&today, code, message);
            s.updated_at = Utc::now();
            let _ = self.repo.save_sync_settings(&s).await;
        }
    }

    /// Fires a background sync after a local save when `trigger_mode == SyncTriggerMode::OnSave`.
    pub fn trigger_on_save_if_enabled(self: &Arc<Self>) {
        let manager = Arc::clone(self);
        tokio::spawn(async move {
            let Ok(settings) = manager.repo.load_sync_settings().await else {
                return;
            };
            if settings.trigger_mode != SyncTriggerMode::OnSave {
                return;
            }
            if !manager.has_active_backend(&settings) {
                return;
            }
            if let Err(err) = manager.sync_configured().await {
                tracing::warn!("on-save cloud sync skipped/failed: {err}");
            }
        });
    }

    pub async fn should_sync_on_exit(&self) -> bool {
        let today = today_local_date_str();
        let Ok(settings) = self.repo.load_sync_settings().await else {
            return false;
        };
        settings.trigger_mode == SyncTriggerMode::OnExit
            && !settings.quota.is_blocked_for_date(&today)
            && self.has_active_backend(&settings)
    }

    pub async fn sync_on_exit_if_enabled(&self) {
        if !self.should_sync_on_exit().await {
            return;
        }
        if let Err(err) = self.sync_configured().await {
            tracing::warn!("on-exit cloud sync failed: {err}");
        }
    }

    fn has_active_backend(&self, settings: &SyncSettings) -> bool {
        if settings.active_provider.as_deref() == Some("google_drive") {
            return build_google_auth_status(self.secrets.as_ref()).connected;
        }
        settings.backend_config_json.is_some()
            || build_google_auth_status(self.secrets.as_ref()).connected
    }

    async fn ensure_quota_allowed(&self, today: &str) -> Result<SyncSettings, StorageError> {
        let mut settings = self.repo.load_sync_settings().await?;
        let before = settings.quota.clone();
        settings.quota.clear_stale_dates(today);
        if settings.quota != before {
            settings.updated_at = Utc::now();
            self.repo.save_sync_settings(&settings).await?;
        }
        if settings.quota.is_blocked_for_date(today) {
            return Err(StorageError::QuotaPausedForToday {
                date: today.to_string(),
                status: settings.quota.last_error_status.unwrap_or(429),
                message: settings
                    .quota
                    .last_error_message
                    .clone()
                    .unwrap_or_else(|| "API quota exceeded".to_string()),
            });
        }
        Ok(settings)
    }

    async fn finalize_sync_result(
        &self,
        settings: &mut SyncSettings,
        result: Result<SyncResultDto, StorageError>,
        persisted_cfg: Option<&CloudBackendConfig>,
        today: &str,
    ) -> Result<SyncResultDto, StorageError> {
        match result {
            Ok(dto) => {
                settings.last_synced_at = Some(dto.synced_at);
                settings.last_sync_error = None;
                if let Some(cfg) = persisted_cfg {
                    let sanitized = self.strip_and_store_config_secrets(cfg)?;
                    settings.active_provider = Some(provider_name(&sanitized).to_string());
                    settings.backend_config_json = match sanitized {
                        CloudBackendConfig::GoogleDrive { .. } => None,
                        other => Some(serde_json::to_string(&other)?),
                    };
                }
                settings.updated_at = Utc::now();
                self.repo.save_sync_settings(settings).await?;
                Ok(dto)
            }
            Err(StorageError::QuotaExceeded { status, message }) => {
                settings
                    .quota
                    .record_quota_exceeded(today, status, &message);
                settings.last_sync_error = Some(format!("HTTP {status}: {message}"));
                settings.updated_at = Utc::now();
                self.repo.save_sync_settings(settings).await?;
                Err(StorageError::QuotaExceeded { status, message })
            }
            Err(err) => {
                settings.last_sync_error = Some(err.to_string());
                settings.updated_at = Utc::now();
                self.repo.save_sync_settings(settings).await?;
                Err(err)
            }
        }
    }

    fn strip_and_store_config_secrets(
        &self,
        config: &CloudBackendConfig,
    ) -> Result<CloudBackendConfig, StorageError> {
        Ok(match config {
            CloudBackendConfig::LocalFs { root } => {
                CloudBackendConfig::LocalFs { root: root.clone() }
            }
            CloudBackendConfig::WebDav {
                endpoint,
                root,
                username,
                password,
            } => {
                if let Some(pass) = password.as_deref().filter(|s| !s.is_empty()) {
                    self.secrets.set(KEY_WEBDAV_PASSWORD, pass)?;
                }
                CloudBackendConfig::WebDav {
                    endpoint: endpoint.clone(),
                    root: root.clone(),
                    username: username.clone(),
                    password: None,
                }
            }
            CloudBackendConfig::GoogleDrive { root, .. } => CloudBackendConfig::GoogleDrive {
                root: root.clone(),
                access_token: String::new(),
            },
            CloudBackendConfig::OneDrive { root, access_token } => {
                if !access_token.trim().is_empty() {
                    self.secrets.set(KEY_ONEDRIVE_TOKEN, access_token.trim())?;
                }
                CloudBackendConfig::OneDrive {
                    root: root.clone(),
                    access_token: String::new(),
                }
            }
            CloudBackendConfig::Dropbox { root, access_token } => {
                if !access_token.trim().is_empty() {
                    self.secrets.set(KEY_DROPBOX_TOKEN, access_token.trim())?;
                }
                CloudBackendConfig::Dropbox {
                    root: root.clone(),
                    access_token: String::new(),
                }
            }
        })
    }

    fn hydrate_config_secrets(&self, config: &mut CloudBackendConfig) -> Result<(), StorageError> {
        match config {
            CloudBackendConfig::WebDav { password, .. } => {
                if password.is_none() {
                    *password = self
                        .secrets
                        .get(KEY_WEBDAV_PASSWORD)?
                        .map(|z| z.to_string());
                }
            }
            CloudBackendConfig::OneDrive { access_token, .. } => {
                if access_token.trim().is_empty()
                    && let Some(tok) = self.secrets.get(KEY_ONEDRIVE_TOKEN)?
                {
                    *access_token = tok.to_string();
                }
            }
            CloudBackendConfig::Dropbox { access_token, .. } => {
                if access_token.trim().is_empty()
                    && let Some(tok) = self.secrets.get(KEY_DROPBOX_TOKEN)?
                {
                    *access_token = tok.to_string();
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn save_google_credentials_and_clear_stale(
    secrets: &dyn SecretStore,
    req: &SaveGoogleCredentialsRequest,
) -> Result<(), StorageError> {
    crate::gdrive::save_google_credentials(secrets, &req.client_id, &req.client_secret)
}

fn provider_name(config: &CloudBackendConfig) -> &'static str {
    match config {
        CloudBackendConfig::LocalFs { .. } => "local_fs",
        CloudBackendConfig::WebDav { .. } => "webdav",
        CloudBackendConfig::GoogleDrive { .. } => "google_drive",
        CloudBackendConfig::OneDrive { .. } => "one_drive",
        CloudBackendConfig::Dropbox { .. } => "dropbox",
    }
}
