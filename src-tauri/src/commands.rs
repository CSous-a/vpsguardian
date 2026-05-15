use crate::connection::ssh::{SshAuth, SshProvider};
use crate::connection::MetricsProvider;
use crate::error::{AppError, AppResult};
use crate::metrics::{MetricsSnapshot, SystemInfo};
use crate::storage::vault::{ServerRecord, StoredAuth};
use crate::storage::{ServerInput, ServerSummary, Vault};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::State;
use tokio::sync::Mutex;

const IDLE_TIMEOUT: Duration = Duration::from_secs(300); // 5 min

pub struct AppState {
    pub vault: Arc<Mutex<Vault>>,
}

#[derive(Serialize)]
pub struct VaultStatus {
    pub exists: bool,
    pub unlocked: bool,
}

#[tauri::command]
pub async fn vault_status(state: State<'_, AppState>) -> AppResult<VaultStatus> {
    let mut v = state.vault.lock().await;
    // Auto-lock if idle too long.
    if let Some(idle) = v.idle_since() {
        if idle > IDLE_TIMEOUT {
            v.lock();
        }
    }
    Ok(VaultStatus {
        exists: v.exists(),
        unlocked: v.unlocked(),
    })
}

#[tauri::command]
pub async fn vault_create(password: String, state: State<'_, AppState>) -> AppResult<()> {
    let mut v = state.vault.lock().await;
    v.create(&password)
}

#[tauri::command]
pub async fn vault_unlock(password: String, state: State<'_, AppState>) -> AppResult<()> {
    let mut v = state.vault.lock().await;
    v.unlock(&password)
}

#[tauri::command]
pub async fn vault_lock(state: State<'_, AppState>) -> AppResult<()> {
    let mut v = state.vault.lock().await;
    v.lock();
    Ok(())
}

#[tauri::command]
pub async fn list_servers(state: State<'_, AppState>) -> AppResult<Vec<ServerSummary>> {
    let mut v = state.vault.lock().await;
    guard_idle(&mut v)?;
    v.touch();
    v.list()
}

#[tauri::command]
pub async fn add_server(
    input: ServerInput,
    state: State<'_, AppState>,
) -> AppResult<ServerSummary> {
    let mut v = state.vault.lock().await;
    guard_idle(&mut v)?;
    v.touch();
    v.add(input)
}

#[tauri::command]
pub async fn remove_server(id: String, state: State<'_, AppState>) -> AppResult<()> {
    let mut v = state.vault.lock().await;
    guard_idle(&mut v)?;
    v.touch();
    v.remove(&id)
}

#[tauri::command]
pub async fn test_connection(id: String, state: State<'_, AppState>) -> AppResult<bool> {
    let provider = build_provider(&state, &id).await?;
    match provider.fetch().await {
        Ok(_) => Ok(true),
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn fetch_metrics(
    id: String,
    state: State<'_, AppState>,
) -> AppResult<MetricsSnapshot> {
    let provider = build_provider(&state, &id).await?;
    let (_, snap) = provider.fetch().await?;
    Ok(snap)
}

#[tauri::command]
pub async fn fetch_system_info(
    id: String,
    state: State<'_, AppState>,
) -> AppResult<SystemInfo> {
    let provider = build_provider(&state, &id).await?;
    let (info, _) = provider.fetch().await?;
    Ok(info)
}

async fn build_provider(
    state: &State<'_, AppState>,
    id: &str,
) -> AppResult<Box<dyn MetricsProvider>> {
    let record: ServerRecord = {
        let mut v = state.vault.lock().await;
        guard_idle(&mut v)?;
        v.touch();
        v.get(id)?
    };
    let auth = match record.auth {
        StoredAuth::Password { value } => SshAuth::Password(value),
        StoredAuth::Key { path, passphrase } => SshAuth::Key {
            path: PathBuf::from(path),
            passphrase,
        },
    };
    Ok(Box::new(SshProvider {
        host: record.host,
        port: record.port,
        username: record.username,
        auth,
    }))
}

fn guard_idle(v: &mut Vault) -> AppResult<()> {
    if let Some(idle) = v.idle_since() {
        if idle > IDLE_TIMEOUT {
            v.lock();
            return Err(AppError::VaultLocked);
        }
    }
    if !v.unlocked() {
        return Err(AppError::VaultLocked);
    }
    Ok(())
}
