use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;
use zeroize::Zeroizing;

use crate::error::StorageError;

pub const KEY_GOOGLE_CLIENT_ID: &str = "google_client_id";
pub const KEY_GOOGLE_CLIENT_SECRET: &str = "google_client_secret";
pub const KEY_GOOGLE_ACCESS_TOKEN: &str = "google_access_token";
pub const KEY_GOOGLE_REFRESH_TOKEN: &str = "google_refresh_token";
pub const KEY_GOOGLE_TOKEN_EXPIRES_AT: &str = "google_token_expires_at";
pub const KEY_WEBDAV_PASSWORD: &str = "webdav_password";
pub const KEY_ONEDRIVE_TOKEN: &str = "one_drive_access_token";
pub const KEY_DROPBOX_TOKEN: &str = "dropbox_access_token";
pub const KEY_AI_ANTHROPIC_KEY: &str = "ai_anthropic_api_key";
pub const KEY_AI_GEMINI_KEY: &str = "ai_gemini_api_key";
pub const KEY_AI_OPENAI_KEY: &str = "ai_openai_api_key";
pub const KEY_AI_LOCAL_LLM_KEY: &str = "ai_local_llm_api_key";
pub const KEY_AI_REMOTE_API_TOKEN: &str = "ai_remote_api_token";

/// Abstraction for secure local secret storage (OS credential vault or AES-256-GCM vault file).
/// Secret values are wrapped in [`Zeroizing`] so memory is scrubbed on drop.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, StorageError>;
    fn set(&self, key: &str, value: &str) -> Result<(), StorageError>;
    fn delete(&self, key: &str) -> Result<(), StorageError>;
    fn backend_label(&self) -> &'static str;
}

/// Masks a Google OAuth Client ID for safe UI display (never reveals the full identifier).
pub fn mask_client_id(id: &str) -> String {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 12 {
        return "••••••••".to_string();
    }
    let prefix: String = chars.iter().take(6).collect();
    let suffix: String = chars
        .iter()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{prefix}••••{suffix}")
}

/// In-memory secret store used for automated tests.
#[derive(Default)]
pub struct MemorySecretStore {
    entries: RwLock<BTreeMap<String, Zeroizing<String>>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, StorageError> {
        let guard = self
            .entries
            .read()
            .map_err(|_| StorageError::SecretStore("secret store lock poisoned".to_string()))?;
        Ok(guard.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), StorageError> {
        let mut guard = self
            .entries
            .write()
            .map_err(|_| StorageError::SecretStore("secret store lock poisoned".to_string()))?;
        guard.insert(key.to_string(), Zeroizing::new(value.to_string()));
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), StorageError> {
        let mut guard = self
            .entries
            .write()
            .map_err(|_| StorageError::SecretStore("secret store lock poisoned".to_string()))?;
        guard.remove(key);
        Ok(())
    }

    fn backend_label(&self) -> &'static str {
        "In-Memory Test Vault"
    }
}

/// AES-256-GCM authenticated encrypted local file vault.
/// Each write generates a fresh random 96-bit nonce and enforces `0o600` permissions on Unix.
pub struct EncryptedFileSecretStore {
    key_path: PathBuf,
    vault_path: PathBuf,
    guard: RwLock<()>,
}

impl EncryptedFileSecretStore {
    pub fn new(dir: &Path) -> Self {
        Self {
            key_path: dir.join(".cofestory_vault.key"),
            vault_path: dir.join(".cofestory_vault.enc"),
            guard: RwLock::new(()),
        }
    }

    fn load_or_create_key(&self) -> Result<Zeroizing<[u8; 32]>, StorageError> {
        if self.key_path.exists() {
            let bytes = std::fs::read(&self.key_path)?;
            if bytes.len() != 32 {
                return Err(StorageError::SecretStore(
                    "invalid vault key length".to_string(),
                ));
            }
            let mut key = Zeroizing::new([0u8; 32]);
            key.copy_from_slice(&bytes);
            return Ok(key);
        }

        if let Some(parent) = self.key_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let mut key = Zeroizing::new([0u8; 32]);
        rand::thread_rng().fill_bytes(&mut *key);
        write_restricted_file(&self.key_path, &*key)?;
        Ok(key)
    }

    fn read_map(&self) -> Result<BTreeMap<String, String>, StorageError> {
        if !self.vault_path.exists() {
            return Ok(BTreeMap::new());
        }
        let raw = std::fs::read(&self.vault_path)?;
        if raw.len() < 12 {
            return Err(StorageError::SecretStore(
                "corrupted encrypted vault file".to_string(),
            ));
        }
        let key = self.load_or_create_key()?;
        let cipher = Aes256Gcm::new_from_slice(&*key)
            .map_err(|_| StorageError::SecretStore("failed to initialize cipher".to_string()))?;
        let nonce = Nonce::from_slice(&raw[..12]);
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(nonce, &raw[12..])
                .map_err(|_| StorageError::SecretStore("vault decryption failed".to_string()))?,
        );
        serde_json::from_slice(&plaintext).map_err(StorageError::from)
    }

    fn write_map(&self, map: &BTreeMap<String, String>) -> Result<(), StorageError> {
        if let Some(parent) = self.vault_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let key = self.load_or_create_key()?;
        let cipher = Aes256Gcm::new_from_slice(&*key)
            .map_err(|_| StorageError::SecretStore("failed to initialize cipher".to_string()))?;
        let plaintext = Zeroizing::new(serde_json::to_vec(map)?);
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_ref())
            .map_err(|_| StorageError::SecretStore("vault encryption failed".to_string()))?;
        let mut out = Vec::with_capacity(12 + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        write_restricted_file(&self.vault_path, &out)
    }
}

impl SecretStore for EncryptedFileSecretStore {
    fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, StorageError> {
        let _lock = self
            .guard
            .read()
            .map_err(|_| StorageError::SecretStore("vault lock poisoned".to_string()))?;
        let map = self.read_map()?;
        Ok(map.get(key).cloned().map(Zeroizing::new))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), StorageError> {
        let _lock = self
            .guard
            .write()
            .map_err(|_| StorageError::SecretStore("vault lock poisoned".to_string()))?;
        let mut map = self.read_map()?;
        map.insert(key.to_string(), value.to_string());
        self.write_map(&map)
    }

    fn delete(&self, key: &str) -> Result<(), StorageError> {
        let _lock = self
            .guard
            .write()
            .map_err(|_| StorageError::SecretStore("vault lock poisoned".to_string()))?;
        let mut map = self.read_map()?;
        if map.remove(key).is_some() {
            self.write_map(&map)?;
        }
        Ok(())
    }

    fn backend_label(&self) -> &'static str {
        "Encrypted Local Vault (AES-256-GCM)"
    }
}

fn write_restricted_file(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    std::fs::write(path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        let _ = std::fs::set_permissions(path, perms);
    }
    Ok(())
}

/// Cross-platform secret store:
/// - Windows: OS Credential Manager (`keyring`), falling back to AES-256-GCM encrypted file vault.
/// - macOS: OS Keychain (`keyring`), falling back to AES-256-GCM encrypted file vault.
/// - Linux / other: AES-256-GCM encrypted file vault (`0o600`).
pub struct PlatformSecretStore {
    fallback: EncryptedFileSecretStore,
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    use_os_keyring: bool,
}

impl PlatformSecretStore {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    const SERVICE_NAME: &'static str = "io.othkkartho.cofestory";

    pub fn new(data_dir: &Path) -> Self {
        let fallback = EncryptedFileSecretStore::new(data_dir);
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            let use_os_keyring =
                keyring::Entry::new(Self::SERVICE_NAME, "__cofestory_probe").is_ok();
            Self {
                fallback,
                use_os_keyring,
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Self { fallback }
        }
    }
}

impl SecretStore for PlatformSecretStore {
    fn get(&self, key: &str) -> Result<Option<Zeroizing<String>>, StorageError> {
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        if self.use_os_keyring
            && let Ok(entry) = keyring::Entry::new(Self::SERVICE_NAME, key)
        {
            match entry.get_password() {
                Ok(val) => return Ok(Some(Zeroizing::new(val))),
                Err(keyring::Error::NoEntry) => return self.fallback.get(key),
                Err(_) => return self.fallback.get(key),
            }
        }
        self.fallback.get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), StorageError> {
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        if self.use_os_keyring
            && let Ok(entry) = keyring::Entry::new(Self::SERVICE_NAME, key)
            && entry.set_password(value).is_ok()
        {
            return Ok(());
        }
        self.fallback.set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), StorageError> {
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        if self.use_os_keyring
            && let Ok(entry) = keyring::Entry::new(Self::SERVICE_NAME, key)
        {
            let _ = entry.delete_credential();
        }
        self.fallback.delete(key)
    }

    fn backend_label(&self) -> &'static str {
        #[cfg(target_os = "windows")]
        if self.use_os_keyring {
            return "Windows Credential Manager";
        }
        #[cfg(target_os = "macos")]
        if self.use_os_keyring {
            return "macOS Keychain";
        }
        self.fallback.backend_label()
    }
}
