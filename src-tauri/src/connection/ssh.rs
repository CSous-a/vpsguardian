use crate::connection::MetricsProvider;
use crate::error::{AppError, AppResult};
use crate::metrics::{parsers, MetricsSnapshot, SystemInfo};
use async_trait::async_trait;
use russh::client::{Config, Handler};
use russh::ChannelMsg;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum SshAuth {
    Password(String),
    Key {
        path: PathBuf,
        passphrase: Option<String>,
    },
}

pub struct SshProvider {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: SshAuth,
}

impl SshProvider {
    pub async fn run_script(&self, script: &str) -> AppResult<String> {
        let config = Arc::new(Config {
            inactivity_timeout: Some(Duration::from_secs(30)),
            ..Default::default()
        });

        let mut session = russh::client::connect(
            config,
            (self.host.as_str(), self.port),
            ClientHandler,
        )
        .await
        .map_err(|e| AppError::Ssh(format!("connect: {}", e)))?;

        let authed = match &self.auth {
            SshAuth::Password(pw) => session
                .authenticate_password(&self.username, pw)
                .await
                .map_err(|e| AppError::Ssh(format!("auth: {}", e)))?,
            SshAuth::Key { path, passphrase } => {
                let expanded = expand_tilde(path);
                let key = russh_keys::load_secret_key(&expanded, passphrase.as_deref())
                    .map_err(|e| AppError::Ssh(format!("key load: {}", e)))?;
                session
                    .authenticate_publickey(&self.username, Arc::new(key))
                    .await
                    .map_err(|e| AppError::Ssh(format!("auth: {}", e)))?
            }
        };
        if !authed {
            return Err(AppError::Ssh("authentication failed".into()));
        }

        let mut channel = session
            .channel_open_session()
            .await
            .map_err(|e| AppError::Ssh(format!("open channel: {}", e)))?;
        channel
            .exec(true, script)
            .await
            .map_err(|e| AppError::Ssh(format!("exec: {}", e)))?;

        let mut output: Vec<u8> = Vec::with_capacity(8192);
        let mut exit_code: Option<u32> = None;

        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { ref data } => output.extend_from_slice(data),
                ChannelMsg::ExtendedData { ref data, .. } => {
                    output.extend_from_slice(data)
                }
                ChannelMsg::ExitStatus { exit_status } => {
                    exit_code = Some(exit_status);
                }
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }

        let _ = session
            .disconnect(russh::Disconnect::ByApplication, "", "")
            .await;

        if let Some(code) = exit_code {
            if code != 0 {
                tracing::warn!("remote script exit code = {}", code);
            }
        }
        Ok(String::from_utf8_lossy(&output).into_owned())
    }
}

#[async_trait]
impl MetricsProvider for SshProvider {
    async fn fetch(&self) -> AppResult<(SystemInfo, MetricsSnapshot)> {
        let raw = self.run_script(parsers::COLLECT_SCRIPT).await?;
        parsers::parse_all(&raw)
    }
}

fn expand_tilde(p: &PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    p.clone()
}

struct ClientHandler;

#[async_trait]
impl Handler for ClientHandler {
    type Error = russh::Error;

    /// TODO: persist server fingerprints (known_hosts-style) and reject unknown.
    /// For now we Trust On First Use — same behaviour as `ssh -o StrictHostKeyChecking=no`.
    async fn check_server_key(
        &mut self,
        _server_public_key: &russh_keys::key::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}
