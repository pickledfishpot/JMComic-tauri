use std::sync::{Arc, Mutex};

use crate::CoreError;

pub trait SecureStore: Send + Sync {
    fn load(&self) -> Result<Option<String>, CoreError>;
    fn save(&self, secret: &str) -> Result<(), CoreError>;
    fn delete(&self) -> Result<(), CoreError>;
}

#[derive(Debug, Default, Clone)]
pub struct MemorySecureStore {
    secret: Arc<Mutex<Option<String>>>,
}

impl SecureStore for MemorySecureStore {
    fn load(&self) -> Result<Option<String>, CoreError> {
        self.secret
            .lock()
            .map(|value| value.clone())
            .map_err(|_| CoreError::SecureStore("memory store is poisoned".into()))
    }

    fn save(&self, secret: &str) -> Result<(), CoreError> {
        let mut value = self
            .secret
            .lock()
            .map_err(|_| CoreError::SecureStore("memory store is poisoned".into()))?;
        *value = Some(secret.to_owned());
        Ok(())
    }

    fn delete(&self) -> Result<(), CoreError> {
        let mut value = self
            .secret
            .lock()
            .map_err(|_| CoreError::SecureStore("memory store is poisoned".into()))?;
        *value = None;
        Ok(())
    }
}
