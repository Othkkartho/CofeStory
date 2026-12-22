use chrono::Utc;
use cofestory_core::{CloudBackendConfig, SyncResultDto, SyncSnapshot, merge_lww};
use opendal::{ErrorKind, Operator, services};

use crate::error::StorageError;
use crate::repository::StorageRepository;

/// Default remote snapshot path inside the configured OpenDAL root.
pub const SNAPSHOT_PATH: &str = "CofeStoryData/snapshot.json";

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
            Err(err) => return Err(StorageError::from(err)),
        };

        let local_snapshot = repo.export_snapshot().await?;
        let (mut merged, report) = merge_lww(&local_snapshot, &remote_snapshot);
        merged.exported_at = now;

        repo.apply_snapshot(&merged).await?;

        let serialized = serde_json::to_vec_pretty(&merged)?;
        op.write(SNAPSHOT_PATH, serialized).await?;

        Ok(SyncResultDto {
            synced_at: now,
            remote_path: SNAPSHOT_PATH.to_string(),
            report,
        })
    }
}
