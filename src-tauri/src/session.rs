use jmcomic_core::{
    CoreError,
    session::{LoginInput, MockSessionTransport, SecureStore, SessionService, SessionView},
};
use tauri::{Manager, State};

use crate::error::CommandError;

const SERVICE_NAME: &str = "com.fish.jmcomic.tauri";
const ACCOUNT_NAME: &str = "jm-session";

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

pub type PlatformSessionService = SessionService<MockSessionTransport, PlatformSecureStore>;

pub fn setup(app: &mut tauri::App) {
    app.manage(PlatformSessionService::new(
        MockSessionTransport::default(),
        PlatformSecureStore,
    ));
}

#[tauri::command]
pub fn session_snapshot(
    state: State<'_, PlatformSessionService>,
) -> Result<SessionView, CommandError> {
    state.restore().map_err(Into::into)
}

#[tauri::command]
pub fn login(
    input: LoginInput,
    state: State<'_, PlatformSessionService>,
) -> Result<SessionView, CommandError> {
    state.login(input).map_err(Into::into)
}

#[tauri::command]
pub fn logout(state: State<'_, PlatformSessionService>) -> Result<SessionView, CommandError> {
    state.logout().map_err(Into::into)
}
