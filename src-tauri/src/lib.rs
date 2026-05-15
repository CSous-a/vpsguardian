mod commands;
mod connection;
mod error;
mod metrics;
mod storage;

use commands::AppState;
use std::sync::Arc;
use storage::vault::{self, Vault};
use tokio::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vpsguardian=info,warn".into()),
        )
        .try_init()
        .ok();

    let vault_path = vault::default_path().expect("failed to resolve config dir");
    let vault = Vault::open_or_empty(vault_path).expect("failed to open vault");
    let state = AppState {
        vault: Arc::new(Mutex::new(vault)),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::vault_status,
            commands::vault_create,
            commands::vault_unlock,
            commands::vault_lock,
            commands::list_servers,
            commands::add_server,
            commands::remove_server,
            commands::test_connection,
            commands::fetch_metrics,
            commands::fetch_system_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
