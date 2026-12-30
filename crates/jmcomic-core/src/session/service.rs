use crate::CoreError;

use super::{LoginInput, SecureStore, SessionTransport, SessionView};

pub struct SessionService<T: SessionTransport, S: SecureStore> {
    transport: T,
    store: S,
}

impl<T: SessionTransport, S: SecureStore> SessionService<T, S> {
    pub fn new(transport: T, store: S) -> Self {
        Self { transport, store }
    }

    pub async fn restore(&self) -> Result<SessionView, CoreError> {
        let Some(secret) = self.store.load()? else {
            return Ok(SessionView::anonymous());
        };

        match self.transport.restore_session(&secret).await {
            Ok(user) => Ok(SessionView::authenticated(user)),
            Err(CoreError::Unauthorized) => {
                self.store.delete()?;
                Ok(SessionView::anonymous())
            }
            Err(error) => Err(error),
        }
    }

    pub async fn login(&self, input: LoginInput) -> Result<SessionView, CoreError> {
        if input.username.trim().is_empty() {
            return Err(CoreError::InvalidInput("请输入用户名".into()));
        }
        if input.password.is_empty() {
            return Err(CoreError::InvalidInput("请输入密码".into()));
        }

        let session = self.transport.login(&input).await?;
        self.store.save(&session.secret)?;
        Ok(SessionView::authenticated(session.user))
    }

    pub fn logout(&self) -> Result<SessionView, CoreError> {
        self.store.delete()?;
        Ok(SessionView::anonymous())
    }
}
