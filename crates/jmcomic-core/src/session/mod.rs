mod model;
mod service;
mod store;
mod transport;

pub use model::{AuthenticatedSession, LoginInput, SessionView, UserProfile};
pub use service::SessionService;
pub use store::{MemorySecureStore, SecureStore};
pub use transport::{MOCK_PASSWORD, MOCK_USERNAME, MockSessionTransport, SessionTransport};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreError;

    fn input(password: &str) -> LoginInput {
        LoginInput {
            username: MOCK_USERNAME.to_owned(),
            password: password.to_owned(),
        }
    }

    #[test]
    fn login_success_persists_and_restores_session() {
        let service = SessionService::new(
            MockSessionTransport::default(),
            MemorySecureStore::default(),
        );

        let login = service.login(input(MOCK_PASSWORD)).unwrap();
        assert!(login.authenticated);
        assert_eq!(login.user.unwrap().username, MOCK_USERNAME);

        let restored = service.restore().unwrap();
        assert!(restored.authenticated);
        assert_eq!(restored.user.unwrap().id, "mock-user");
    }

    #[test]
    fn wrong_password_never_writes_a_session() {
        let service = SessionService::new(
            MockSessionTransport::default(),
            MemorySecureStore::default(),
        );

        let error = service.login(input("wrong-password")).unwrap_err();
        assert!(matches!(error, CoreError::InvalidCredentials));
        assert!(!service.restore().unwrap().authenticated);
    }

    #[test]
    fn network_failure_never_writes_a_session() {
        let service = SessionService::new(
            MockSessionTransport::with_network_failure(),
            MemorySecureStore::default(),
        );

        let error = service.login(input(MOCK_PASSWORD)).unwrap_err();
        assert!(matches!(error, CoreError::Transport(_)));
        assert!(!service.restore().unwrap().authenticated);
    }

    #[test]
    fn invalid_saved_session_is_cleared() {
        let store = MemorySecureStore::default();
        store.save("invalid-cookie").unwrap();
        let service = SessionService::new(MockSessionTransport::default(), store);

        assert!(!service.restore().unwrap().authenticated);
        assert!(!service.restore().unwrap().authenticated);
    }

    #[test]
    fn logout_clears_the_saved_session() {
        let service = SessionService::new(
            MockSessionTransport::default(),
            MemorySecureStore::default(),
        );
        service.login(input(MOCK_PASSWORD)).unwrap();

        assert!(!service.logout().unwrap().authenticated);
        assert!(!service.restore().unwrap().authenticated);
    }
}
