use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{Local, Utc};
use cofestory_core::{
    CloudBackendConfig, CloudConnectionMode, DetectedCloudFolders, QuotaOverrideRequest,
    SyncOverviewDto, SyncResultDto, SyncSecretStatus, SyncSettings, SyncSnapshot, SyncTriggerMode,
    UpdateSyncSettingsRequest, merge_lww,
};
use opendal::{ErrorKind, Operator, services};
use tokio::sync::Mutex;

use crate::error::StorageError;
use crate::repository::StorageRepository;
use crate::secrets::{
    KEY_DROPBOX_TOKEN, KEY_GOOGLE_DRIVE_TOKEN, KEY_ONEDRIVE_TOKEN, KEY_WEBDAV_PASSWORD, SecretStore,
};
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
            CloudBackendConfig::LocalFs { root }
            | CloudBackendConfig::GoogleDrive {
                mode: CloudConnectionMode::SyncedFolder,
                root,
                ..
            }
            | CloudBackendConfig::OneDrive {
                mode: CloudConnectionMode::SyncedFolder,
                root,
                ..
            }
            | CloudBackendConfig::Dropbox {
                mode: CloudConnectionMode::SyncedFolder,
                root,
                ..
            } => {
                let root = root.trim();
                if root.is_empty() {
                    return Err(StorageError::SyncNotConfigured(
                        "동기화 폴더 경로가 비어 있습니다.".to_string(),
                    ));
                }
                std::fs::create_dir_all(root)?;
                Operator::new(services::Fs::default().root(root))?.finish()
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
            CloudBackendConfig::GoogleDrive {
                mode: CloudConnectionMode::ApiKey,
                root,
                api_key,
            } => {
                let builder = services::Gdrive::default()
                    .root(remote_root(root))
                    .access_token(require_api_key("Google Drive", api_key)?);
                Operator::new(builder)?.finish()
            }
            CloudBackendConfig::OneDrive {
                mode: CloudConnectionMode::ApiKey,
                root,
                api_key,
            } => {
                let builder = services::Onedrive::default()
                    .root(remote_root(root))
                    .access_token(require_api_key("OneDrive", api_key)?);
                Operator::new(builder)?.finish()
            }
            CloudBackendConfig::Dropbox {
                mode: CloudConnectionMode::ApiKey,
                root,
                api_key,
            } => {
                let builder = services::Dropbox::default()
                    .root(remote_root(root))
                    .access_token(require_api_key("Dropbox", api_key)?);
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

/// Returns the trimmed remote root, defaulting to the drive root.
fn remote_root(root: &str) -> &str {
    match root.trim() {
        "" => "/",
        trimmed => trimmed,
    }
}

fn require_api_key<'a>(provider: &str, api_key: &'a str) -> Result<&'a str, StorageError> {
    match api_key.trim() {
        "" => Err(StorageError::SyncNotConfigured(format!(
            "{provider} API 키가 비어 있습니다."
        ))),
        key => Ok(key),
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
    StorageError::from(err)
}

/// High-level sync coordinator managing trigger modes, daily 403/429 quota guard,
/// explicit cost-warning override, and secret vault storage.
#[derive(Clone)]
pub struct SyncManager {
    repo: Arc<SqliteRepository>,
    secrets: Arc<dyn SecretStore>,
    sync_lock: Arc<Mutex<()>>,
}

impl SyncManager {
    pub fn new(repo: Arc<SqliteRepository>, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            repo,
            secrets,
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
        let quota_blocked_today = settings.quota.is_blocked_for_date(today);
        let quota_override_active_today = settings.quota.is_override_active_for_date(today);

        Ok(SyncOverviewDto {
            settings,
            secrets: self.secret_status(),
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

    /// Deletes the stored secret of `provider` (`google_drive`, `one_drive`, `dropbox`, `webdav`).
    pub async fn delete_provider_secret(
        &self,
        provider: &str,
    ) -> Result<SyncOverviewDto, StorageError> {
        let key = match provider {
            "google_drive" => KEY_GOOGLE_DRIVE_TOKEN,
            "one_drive" => KEY_ONEDRIVE_TOKEN,
            "dropbox" => KEY_DROPBOX_TOKEN,
            "webdav" => KEY_WEBDAV_PASSWORD,
            other => {
                return Err(StorageError::SyncNotConfigured(format!(
                    "알 수 없는 클라우드 제공자 '{other}'"
                )));
            }
        };
        self.secrets.delete(key)?;
        self.overview().await
    }

    fn secret_status(&self) -> SyncSecretStatus {
        let has = |key: &str| match self.secrets.get(key) {
            Ok(value) => value.is_some_and(|v| !v.trim().is_empty()),
            Err(err) => {
                // Settings must stay reachable so that the secret can be re-entered.
                tracing::warn!("failed to read sync secret '{key}': {err}");
                false
            }
        };
        SyncSecretStatus {
            secret_storage_backend: self.secrets.backend_label().to_string(),
            has_google_drive_key: has(KEY_GOOGLE_DRIVE_TOKEN),
            has_one_drive_key: has(KEY_ONEDRIVE_TOKEN),
            has_dropbox_key: has(KEY_DROPBOX_TOKEN),
            has_webdav_password: has(KEY_WEBDAV_PASSWORD),
        }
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
    ///
    /// Blank secrets in `config` are filled from the secret store.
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

        let mut hydrated = config.clone();
        self.hydrate_config_secrets(&mut hydrated)?;
        let result = CloudSyncService::sync(self.repo.as_ref(), &hydrated).await;

        self.finalize_sync_result(&mut settings, result, Some(config), today)
            .await
    }

    /// Runs sync using the currently configured active backend.
    pub async fn sync_configured(&self) -> Result<SyncResultDto, StorageError> {
        self.sync_configured_for_date(&today_local_date_str()).await
    }

    pub async fn sync_configured_for_date(
        &self,
        today: &str,
    ) -> Result<SyncResultDto, StorageError> {
        let _guard = self.sync_lock.lock().await;
        let mut settings = self.ensure_quota_allowed(today).await?;

        let config = self.load_backend_config(&settings)?.ok_or_else(|| {
            StorageError::SyncNotConfigured("설정에서 저장소를 먼저 연결해 주세요.".to_string())
        })?;
        let result = CloudSyncService::sync(self.repo.as_ref(), &config).await;

        self.finalize_sync_result(&mut settings, result, None, today)
            .await
    }

    /// Loads the persisted backend config with its secrets filled in.
    fn load_backend_config(
        &self,
        settings: &SyncSettings,
    ) -> Result<Option<CloudBackendConfig>, StorageError> {
        let Some(raw) = settings.backend_config_json.as_deref() else {
            return Ok(None);
        };
        let mut config: CloudBackendConfig = serde_json::from_str(raw)?;
        self.hydrate_config_secrets(&mut config)?;
        Ok(Some(config))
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

    /// Returns true if a backend is configured with everything needed to attempt a sync.
    fn has_active_backend(&self, settings: &SyncSettings) -> bool {
        match self.load_backend_config(settings) {
            Ok(Some(mut config)) => match cloud_drive_secret(&mut config) {
                Some((CloudConnectionMode::ApiKey, api_key, _)) => !api_key.trim().is_empty(),
                _ => true,
            },
            Ok(None) => false,
            Err(err) => {
                tracing::warn!("ignoring unreadable cloud sync config: {err}");
                false
            }
        }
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
                    settings.backend_config_json = Some(serde_json::to_string(&sanitized)?);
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

    /// Moves secrets from `config` into the secret store and returns the config without them.
    /// Blank secrets leave the stored value untouched.
    fn strip_and_store_config_secrets(
        &self,
        config: &CloudBackendConfig,
    ) -> Result<CloudBackendConfig, StorageError> {
        let mut sanitized = config.clone();
        if let CloudBackendConfig::WebDav { password, .. } = &mut sanitized {
            if let Some(pass) = password.take().filter(|s| !s.is_empty()) {
                self.secrets.set(KEY_WEBDAV_PASSWORD, &pass)?;
            }
        } else if let Some((mode, api_key, secret_key)) = cloud_drive_secret(&mut sanitized) {
            if mode == CloudConnectionMode::ApiKey && !api_key.trim().is_empty() {
                self.secrets.set(secret_key, api_key.trim())?;
            }
            api_key.clear();
        }
        Ok(sanitized)
    }

    /// Fills blank secrets in `config` from the secret store.
    fn hydrate_config_secrets(&self, config: &mut CloudBackendConfig) -> Result<(), StorageError> {
        if let CloudBackendConfig::WebDav { password, .. } = config {
            if password.as_deref().is_none_or(str::is_empty) {
                *password = self
                    .secrets
                    .get(KEY_WEBDAV_PASSWORD)?
                    .map(|z| z.to_string());
            }
        } else if let Some((mode, api_key, secret_key)) = cloud_drive_secret(config) {
            if mode == CloudConnectionMode::SyncedFolder {
                api_key.clear();
            } else if api_key.trim().is_empty()
                && let Some(stored) = self.secrets.get(secret_key)?
            {
                *api_key = stored.to_string();
            }
        }
        Ok(())
    }
}

/// Returns the connection mode, API key field, and secret store key of a consumer cloud drive.
fn cloud_drive_secret(
    config: &mut CloudBackendConfig,
) -> Option<(CloudConnectionMode, &mut String, &'static str)> {
    match config {
        CloudBackendConfig::GoogleDrive { mode, api_key, .. } => {
            Some((*mode, api_key, KEY_GOOGLE_DRIVE_TOKEN))
        }
        CloudBackendConfig::OneDrive { mode, api_key, .. } => {
            Some((*mode, api_key, KEY_ONEDRIVE_TOKEN))
        }
        CloudBackendConfig::Dropbox { mode, api_key, .. } => {
            Some((*mode, api_key, KEY_DROPBOX_TOKEN))
        }
        CloudBackendConfig::LocalFs { .. } | CloudBackendConfig::WebDav { .. } => None,
    }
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

/// Finds locally synced cloud drive folders and suggests a `CofeStory` subfolder in each.
///
/// Only existing drive folders are reported; the `CofeStory` subfolder itself may not exist yet.
pub fn detect_cloud_sync_folders() -> DetectedCloudFolders {
    detect_folders(std::env::consts::OS, |key| {
        std::env::var_os(key)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    })
}

fn detect_folders(os: &str, env: impl Fn(&str) -> Option<PathBuf>) -> DetectedCloudFolders {
    let mut google_drive: Vec<PathBuf> = Vec::new();
    let mut one_drive: Vec<PathBuf> = Vec::new();
    let mut dropbox: Vec<PathBuf> = Vec::new();

    if os == "windows" {
        google_drive.extend(
            [
                r"G:\내 드라이브",
                r"G:\My Drive",
                r"H:\내 드라이브",
                r"H:\My Drive",
            ]
            .map(PathBuf::from),
        );
        one_drive.extend(
            ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
                .into_iter()
                .filter_map(&env),
        );
        if let Some(home) = env("USERPROFILE") {
            google_drive.extend(
                ["Google Drive", "Google 드라이브", "내 드라이브"].map(|name| home.join(name)),
            );
            one_drive.push(home.join("OneDrive"));
            dropbox.push(home.join("Dropbox"));
        }
        for base in ["APPDATA", "LOCALAPPDATA"].into_iter().filter_map(&env) {
            dropbox.extend(dropbox_info_paths(&base.join("Dropbox").join("info.json")));
        }
    } else if let Some(home) = env("HOME") {
        if os == "macos" {
            let cloud_storage = home.join("Library").join("CloudStorage");
            for account in dirs_with_prefix(&cloud_storage, "GoogleDrive-") {
                google_drive.extend(["My Drive", "내 드라이브"].map(|name| account.join(name)));
            }
            one_drive.extend(dirs_with_prefix(&cloud_storage, "OneDrive-"));
            dropbox.push(cloud_storage.join("Dropbox"));
        }
        google_drive.push(home.join("Google Drive"));
        one_drive.push(home.join("OneDrive"));
        dropbox.push(home.join("Dropbox"));
    }

    let ignore_case = os == "windows";
    DetectedCloudFolders {
        google_drive: suggest_app_folders(google_drive, ignore_case),
        one_drive: suggest_app_folders(one_drive, ignore_case),
        dropbox: suggest_app_folders(dropbox, ignore_case),
    }
}

/// Keeps existing directories, appends `CofeStory`, and removes duplicates preserving order.
fn suggest_app_folders(candidates: Vec<PathBuf>, ignore_case: bool) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    candidates
        .into_iter()
        .filter(|dir| dir.is_dir())
        .map(|dir| dir.join("CofeStory").to_string_lossy().into_owned())
        .filter(|path| {
            seen.insert(if ignore_case {
                path.to_lowercase()
            } else {
                path.clone()
            })
        })
        .collect()
}

/// Lists entries of `parent` whose name starts with `prefix`, sorted by path.
fn dirs_with_prefix(parent: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
        .map(|entry| entry.path())
        .collect();
    dirs.sort();
    dirs
}

/// Reads the account folder paths recorded in the Dropbox client's `info.json`.
fn dropbox_info_paths(info_json: &Path) -> Vec<PathBuf> {
    let Some(info) = std::fs::read(info_json)
        .ok()
        .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok())
    else {
        return Vec::new();
    };
    ["personal", "business"]
        .into_iter()
        .filter_map(|account| info.get(account)?.get("path")?.as_str())
        .map(PathBuf::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Creates each directory below `home` and runs detection with only `vars` set.
    fn detect(os: &str, home: &Path, dirs: &[&str], vars: &[(&str, &str)]) -> DetectedCloudFolders {
        for dir in dirs {
            std::fs::create_dir_all(home.join(dir)).unwrap();
        }
        detect_folders(os, |key| {
            vars.iter()
                .find(|(name, _)| *name == key)
                .map(|(_, rel)| home.join(rel))
        })
    }

    fn app_folder(home: &Path, dir: &str) -> String {
        home.join(dir)
            .join("CofeStory")
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn windows_detection_reads_dropbox_info_and_removes_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        std::fs::create_dir_all(home.join("AppData/Dropbox")).unwrap();
        std::fs::create_dir_all(home.join("Work")).unwrap();
        let info = serde_json::json!({
            "personal": { "path": home.join("Dropbox") },
            "business": { "path": home.join("Work") }
        });
        std::fs::write(home.join("AppData/Dropbox/info.json"), info.to_string()).unwrap();

        let found = detect(
            "windows",
            home,
            &["내 드라이브", "OneDrive", "Dropbox"],
            &[
                ("USERPROFILE", ""),
                ("OneDrive", "OneDrive"),
                ("OneDriveConsumer", "OneDrive"),
                ("OneDriveCommercial", "missing"),
                ("APPDATA", "AppData"),
                ("LOCALAPPDATA", "missing"),
            ],
        );
        // Real G:/H: drives on the test machine may also be reported.
        assert!(
            found
                .google_drive
                .contains(&app_folder(home, "내 드라이브"))
        );
        assert_eq!(found.one_drive, [app_folder(home, "OneDrive")]);
        assert_eq!(
            found.dropbox,
            [app_folder(home, "Dropbox"), app_folder(home, "Work")]
        );
    }

    #[test]
    fn macos_and_linux_detection() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let cloud = Path::new("Library").join("CloudStorage");
        let gdrive = cloud.join("GoogleDrive-me").join("My Drive");
        let gdrive = gdrive.to_str().unwrap();
        let onedrive = cloud.join("OneDrive-Personal");
        let onedrive = onedrive.to_str().unwrap();
        let vars = [("HOME", "")];

        let found = detect("macos", home, &[gdrive, onedrive, "Dropbox"], &vars);
        assert_eq!(found.google_drive, [app_folder(home, gdrive)]);
        assert_eq!(found.one_drive, [app_folder(home, onedrive)]);
        assert_eq!(found.dropbox, [app_folder(home, "Dropbox")]);

        let found = detect("linux", home, &[], &vars);
        assert!(found.google_drive.is_empty() && found.one_drive.is_empty());
        assert_eq!(found.dropbox, [app_folder(home, "Dropbox")]);

        assert_eq!(
            detect("linux", home, &[], &[]),
            DetectedCloudFolders::default()
        );
    }
}
