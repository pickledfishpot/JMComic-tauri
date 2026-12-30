use std::{env, time::Duration};

use jmcomic_core::{
    CoreError,
    session::{
        AuthenticatedSession, HttpSessionTransport, LoginInput, MockSessionTransport, SecureStore,
        SessionService, SessionTransport, SessionView, UserProfile,
    },
};
use tauri::{Manager, State};

use crate::error::CommandError;

const SERVICE_NAME: &str = "com.fish.jmcomic.tauri";
const ACCOUNT_NAME: &str = "jm-session";
const SESSION_MODE_ENV: &str = "JMCOMIC_SESSION_MODE";
const SESSION_BASE_URL_ENV: &str = "JMCOMIC_SESSION_BASE_URL";
const SESSION_TIMEOUT: Duration = Duration::from_secs(10);

#[cfg(desktop)]
pub struct PlatformSecureStore;

#[cfg(desktop)]
impl PlatformSecureStore {
    fn entry(&self) -> Result<keyring::Entry, CoreError> {
        keyring::Entry::new(SERVICE_NAME, ACCOUNT_NAME)
            .map_err(|error| CoreError::SecureStore(error.to_string()))
    }
}

#[cfg(desktop)]
impl SecureStore for PlatformSecureStore {
    fn load(&self) -> Result<Option<String>, CoreError> {
        match self.entry()?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(CoreError::SecureStore(error.to_string())),
        }
    }

    fn save(&self, secret: &str) -> Result<(), CoreError> {
        self.entry()?
            .set_password(secret)
            .map_err(|error| CoreError::SecureStore(error.to_string()))
    }

    fn delete(&self) -> Result<(), CoreError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(CoreError::SecureStore(error.to_string())),
        }
    }
}

#[cfg(not(desktop))]
pub struct PlatformSecureStore;

#[cfg(not(desktop))]
impl SecureStore for PlatformSecureStore {
    fn load(&self) -> Result<Option<String>, CoreError> {
        Err(CoreError::SecureStore(
            "platform secure store is not configured".into(),
        ))
    }

    fn save(&self, _secret: &str) -> Result<(), CoreError> {
        Err(CoreError::SecureStore(
            "platform secure store is not configured".into(),
        ))
    }

    fn delete(&self) -> Result<(), CoreError> {
        Err(CoreError::SecureStore(
            "platform secure store is not configured".into(),
        ))
    }
}

pub enum PlatformSessionTransport {
    Mock(MockSessionTransport),
    Http(HttpSessionTransport),
}

impl SessionTransport for PlatformSessionTransport {
    async fn login(&self, input: &LoginInput) -> Result<AuthenticatedSession, CoreError> {
        match self {
            Self::Mock(transport) => transport.login(input).await,
            Self::Http(transport) => transport.login(input).await,
        }
    }

    async fn restore_session(&self, secret: &str) -> Result<UserProfile, CoreError> {
        match self {
            Self::Mock(transport) => transport.restore_session(secret).await,
            Self::Http(transport) => transport.restore_session(secret).await,
        }
    }
}

pub type PlatformSessionService = SessionService<PlatformSessionTransport, PlatformSecureStore>;

fn optional_env(name: &str) -> Result<Option<String>, CoreError> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(CoreError::InvalidInput(format!(
            "{name} 必须是有效的 UTF-8 配置"
        ))),
    }
}

fn session_transport(
    mode: Option<String>,
    base_url: Option<String>,
) -> Result<PlatformSessionTransport, CoreError> {
    match mode.as_deref() {
        Some("mock") => {
            if base_url.is_some() {
                return Err(CoreError::InvalidInput(format!(
                    "{SESSION_MODE_ENV}=mock 时不能配置 {SESSION_BASE_URL_ENV}"
                )));
            }
            Ok(PlatformSessionTransport::Mock(
                MockSessionTransport::default(),
            ))
        }
        None | Some("http") => {
            let transport = match base_url {
                Some(base_url) => HttpSessionTransport::new(&base_url, SESSION_TIMEOUT)?,
                None => HttpSessionTransport::production(SESSION_TIMEOUT)?,
            };
            Ok(PlatformSessionTransport::Http(transport))
        }
        Some(mode) => Err(CoreError::InvalidInput(format!(
            "{SESSION_MODE_ENV} 仅支持 http 或 mock，当前为 {mode}"
        ))),
    }
}

pub fn setup(app: &mut tauri::App) -> Result<(), CoreError> {
    let transport = session_transport(
        optional_env(SESSION_MODE_ENV)?,
        optional_env(SESSION_BASE_URL_ENV)?,
    )?;
    app.manage(PlatformSessionService::new(transport, PlatformSecureStore));
    Ok(())
}

#[tauri::command]
pub async fn session_snapshot(
    state: State<'_, PlatformSessionService>,
) -> Result<SessionView, CommandError> {
    state.restore().await.map_err(Into::into)
}

#[tauri::command]
pub async fn login(
    input: LoginInput,
    state: State<'_, PlatformSessionService>,
) -> Result<SessionView, CommandError> {
    state.login(input).await.map_err(Into::into)
}

#[tauri::command]
pub fn logout(state: State<'_, PlatformSessionService>) -> Result<SessionView, CommandError> {
    state.logout().map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_defaults_to_real_http() {
        let transport = session_transport(None, None).unwrap();
        assert!(matches!(transport, PlatformSessionTransport::Http(_)));
    }

    #[test]
    fn mock_mode_is_explicit_and_rejects_conflicting_url() {
        let transport = session_transport(Some("mock".into()), None).unwrap();
        assert!(matches!(transport, PlatformSessionTransport::Mock(_)));
        assert!(session_transport(Some("mock".into()), Some("http://127.0.0.1:1".into())).is_err());
    }

    #[test]
    fn custom_http_url_and_invalid_mode_are_validated() {
        let transport = session_transport(
            Some("http".into()),
            Some("http://127.0.0.1:18080/api".into()),
        )
        .unwrap();
        assert!(matches!(transport, PlatformSessionTransport::Http(_)));
        assert!(session_transport(Some("unknown".into()), None).is_err());
    }
}
