use crate::error::{AppError, AppResult};
use crate::storage::crypto::{self, KEY_LEN, NONCE_LEN, SALT_LEN};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Instant;
use uuid::Uuid;

/// On-disk file format. The salt is fixed for the file lifetime,
/// the nonce is regenerated on every save.
#[derive(Serialize, Deserialize)]
struct OnDisk {
    version: u32,
    salt: String,       // hex
    nonce: String,      // hex
    ciphertext: String, // hex
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum StoredAuth {
    Password { value: String },
    Key {
        path: String,
        #[serde(default)]
        passphrase: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerRecord {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: StoredAuth,
}

/// Public-facing summary — never includes secrets.
#[derive(Debug, Clone, Serialize)]
pub struct ServerSummary {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_kind: String,
}

impl From<&ServerRecord> for ServerSummary {
    fn from(s: &ServerRecord) -> Self {
        Self {
            id: s.id.clone(),
            label: s.label.clone(),
            host: s.host.clone(),
            port: s.port,
            username: s.username.clone(),
            auth_kind: match &s.auth {
                StoredAuth::Password { .. } => "password".into(),
                StoredAuth::Key { .. } => "key".into(),
            },
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SshAuthInput {
    Password { value: String },
    Key {
        path: String,
        #[serde(default)]
        passphrase: Option<String>,
    },
}

#[derive(Debug, Deserialize)]
pub struct ServerInput {
    pub label: String,
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub username: String,
    pub auth: SshAuthInput,
}

fn default_port() -> u16 {
    22
}

impl From<SshAuthInput> for StoredAuth {
    fn from(a: SshAuthInput) -> Self {
        match a {
            SshAuthInput::Password { value } => StoredAuth::Password { value },
            SshAuthInput::Key { path, passphrase } => StoredAuth::Key { path, passphrase },
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Payload {
    servers: Vec<ServerRecord>,
}

#[derive(Default)]
pub struct Vault {
    path: PathBuf,
    state: VaultState,
}

#[derive(Default)]
enum VaultState {
    #[default]
    Empty,
    Locked {
        salt: [u8; SALT_LEN],
    },
    Unlocked {
        key: [u8; KEY_LEN],
        salt: [u8; SALT_LEN],
        servers: Vec<ServerRecord>,
        unlocked_at: Instant,
    },
}

impl Vault {
    pub fn open_or_empty(path: PathBuf) -> AppResult<Self> {
        let mut v = Self {
            path,
            state: VaultState::Empty,
        };
        if v.path.exists() {
            let bytes = std::fs::read(&v.path)?;
            let on_disk: OnDisk = serde_json::from_slice(&bytes)?;
            let salt = decode_fixed::<SALT_LEN>(&on_disk.salt, "salt")?;
            v.state = VaultState::Locked { salt };
        }
        Ok(v)
    }

    pub fn exists(&self) -> bool {
        !matches!(self.state, VaultState::Empty)
    }

    pub fn unlocked(&self) -> bool {
        matches!(self.state, VaultState::Unlocked { .. })
    }

    pub fn create(&mut self, password: &str) -> AppResult<()> {
        if self.exists() {
            return Err(AppError::VaultAlreadyExists);
        }
        let salt = crypto::random_salt();
        let key = crypto::derive_key(password.as_bytes(), &salt)?;
        self.state = VaultState::Unlocked {
            key,
            salt,
            servers: Vec::new(),
            unlocked_at: Instant::now(),
        };
        self.persist()?;
        Ok(())
    }

    pub fn unlock(&mut self, password: &str) -> AppResult<()> {
        let salt = match &self.state {
            VaultState::Empty => return Err(AppError::VaultNotFound),
            VaultState::Locked { salt } => *salt,
            VaultState::Unlocked { .. } => return Ok(()),
        };

        let bytes = std::fs::read(&self.path)?;
        let on_disk: OnDisk = serde_json::from_slice(&bytes)?;
        let nonce = decode_fixed::<NONCE_LEN>(&on_disk.nonce, "nonce")?;
        let ct = hex::decode(&on_disk.ciphertext)
            .map_err(|e| AppError::Crypto(format!("hex decode: {}", e)))?;

        let key = crypto::derive_key(password.as_bytes(), &salt)?;
        let plaintext = crypto::decrypt(&key, &nonce, &ct)?;
        let payload: Payload = serde_json::from_slice(&plaintext)?;

        self.state = VaultState::Unlocked {
            key,
            salt,
            servers: payload.servers,
            unlocked_at: Instant::now(),
        };
        Ok(())
    }

    pub fn lock(&mut self) {
        if let VaultState::Unlocked { salt, .. } = &self.state {
            let salt = *salt;
            self.state = VaultState::Locked { salt };
        }
    }

    pub fn touch(&mut self) {
        if let VaultState::Unlocked { unlocked_at, .. } = &mut self.state {
            *unlocked_at = Instant::now();
        }
    }

    pub fn idle_since(&self) -> Option<std::time::Duration> {
        match &self.state {
            VaultState::Unlocked { unlocked_at, .. } => Some(unlocked_at.elapsed()),
            _ => None,
        }
    }

    pub fn list(&self) -> AppResult<Vec<ServerSummary>> {
        let servers = self.servers()?;
        Ok(servers.iter().map(ServerSummary::from).collect())
    }

    pub fn get(&self, id: &str) -> AppResult<ServerRecord> {
        let servers = self.servers()?;
        servers
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or(AppError::ServerNotFound)
    }

    pub fn add(&mut self, input: ServerInput) -> AppResult<ServerSummary> {
        self.ensure_unlocked()?;
        let record = ServerRecord {
            id: Uuid::new_v4().to_string(),
            label: input.label,
            host: input.host,
            port: input.port,
            username: input.username,
            auth: input.auth.into(),
        };
        let summary = ServerSummary::from(&record);
        if let VaultState::Unlocked { servers, .. } = &mut self.state {
            servers.push(record);
        }
        self.persist()?;
        Ok(summary)
    }

    pub fn remove(&mut self, id: &str) -> AppResult<()> {
        self.ensure_unlocked()?;
        let mut found = false;
        if let VaultState::Unlocked { servers, .. } = &mut self.state {
            let before = servers.len();
            servers.retain(|s| s.id != id);
            found = servers.len() != before;
        }
        if !found {
            return Err(AppError::ServerNotFound);
        }
        self.persist()?;
        Ok(())
    }

    fn ensure_unlocked(&self) -> AppResult<()> {
        if self.unlocked() {
            Ok(())
        } else {
            Err(AppError::VaultLocked)
        }
    }

    fn servers(&self) -> AppResult<&Vec<ServerRecord>> {
        match &self.state {
            VaultState::Unlocked { servers, .. } => Ok(servers),
            _ => Err(AppError::VaultLocked),
        }
    }

    fn persist(&self) -> AppResult<()> {
        let (key, salt, servers) = match &self.state {
            VaultState::Unlocked {
                key,
                salt,
                servers,
                ..
            } => (key, salt, servers),
            _ => return Err(AppError::VaultLocked),
        };
        let payload = Payload {
            servers: servers.clone(),
        };
        let plaintext = serde_json::to_vec(&payload)?;
        let (ct, nonce) = crypto::encrypt(key, &plaintext)?;
        let on_disk = OnDisk {
            version: 1,
            salt: hex::encode(salt),
            nonce: hex::encode(nonce),
            ciphertext: hex::encode(ct),
        };
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        atomic_write(&self.path, &serde_json::to_vec_pretty(&on_disk)?)?;
        Ok(())
    }
}

fn atomic_write(path: &Path, data: &[u8]) -> AppResult<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn decode_fixed<const N: usize>(s: &str, what: &str) -> AppResult<[u8; N]> {
    let v = hex::decode(s).map_err(|e| AppError::Crypto(format!("{} hex: {}", what, e)))?;
    if v.len() != N {
        return Err(AppError::Crypto(format!("{} wrong length", what)));
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&v);
    Ok(out)
}

pub fn default_path() -> AppResult<PathBuf> {
    let dir = dirs::config_dir()
        .ok_or_else(|| AppError::Other("no config dir".into()))?
        .join("vpsguardian");
    Ok(dir.join("servers.enc"))
}
