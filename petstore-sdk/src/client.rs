use std::sync::Arc;

use crate::api::PetClient;
use crate::api::StoreClient;
use crate::api::UserClient;
use crate::config::ClientConfig;
use crate::config::ClientConfigBuilder;
use crate::core::config_manager::ConfigManager;
use crate::core::HttpClient;
use crate::environment::Environment;
use crate::error::ApiError;

pub struct PetstoreClient {
    pub config: Arc<ConfigManager>,
    http_client: Arc<HttpClient>,
    pub pet: PetClient,
    pub store: StoreClient,
    pub user: UserClient,
}

impl PetstoreClient {
    pub fn new(config: ClientConfig) -> Result<Self, crate::error::ApiError> {
        let http_client = Arc::new(HttpClient::new(config.clone())?);
        let config_manager = Arc::new(ConfigManager::new(config));
        let pet = PetClient::with_shared(http_client.clone(), config_manager.clone());
        let store = StoreClient::with_shared(http_client.clone(), config_manager.clone());
        let user = UserClient::with_shared(http_client.clone(), config_manager.clone());
        Ok(Self {
            config: config_manager,
            http_client,
            pet,
            store,
            user,
        })
    }

    pub fn set_base_url(&self, base_url: impl Into<String>) -> Result<(), ApiError> {
        let url: String = base_url.into();
        self.http_client.set_base_url(url.clone());
        self.config.set_base_url(url);
        Ok(())
    }

    pub fn set_access_token(&self, token: impl Into<String>) -> Result<(), ApiError> {
        let token = token.into();
        self.config.set_access_token(token.clone());
        Ok(())
    }

    pub fn set_api_key(&self, key: impl Into<String>) -> Result<(), ApiError> {
        self.config.set_api_key(key);
        Ok(())
    }
}

/// Builder for creating API clients with custom configuration
pub struct ApiClientBuilder {
    config: ClientConfigBuilder,
}

impl Default for ApiClientBuilder {
    fn default() -> Self {
        Self {
            config: ClientConfig::builder(),
        }
    }
}

impl ApiClientBuilder {
    /// Create a new builder with the specified base URL
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            config: ClientConfig::builder().base_url(base_url),
        }
    }

    /// Set the environment, updating the base URL
    pub fn environment(mut self, environment: Environment) -> Self {
        self.config = self.config.environment(environment);
        self
    }

    /// Set the API key for authentication
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.config = self.config.api_key(key);
        self
    }

    /// Set the bearer token for authentication
    pub fn token(mut self, value: impl Into<String>) -> Self {
        self.config = self.config.token(value);
        self
    }

    /// Set the username for basic authentication
    pub fn username(mut self, value: impl Into<String>) -> Self {
        self.config = self.config.username(value);
        self
    }

    /// Set the password for basic authentication
    pub fn password(mut self, value: impl Into<String>) -> Self {
        self.config = self.config.password(value);
        self
    }

    /// Set the OAuth client ID for client credentials authentication
    pub fn client_id(mut self, value: impl Into<String>) -> Self {
        self.config = self.config.client_id(value);
        self
    }

    /// Set the OAuth client secret for client credentials authentication
    pub fn client_secret(mut self, value: impl Into<String>) -> Self {
        self.config = self.config.client_secret(value);
        self
    }

    /// Set OAuth credentials (client_id and client_secret) for client credentials authentication
    pub fn oauth_credentials(
        mut self,
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
    ) -> Self {
        self.config = self.config.oauth_credentials(client_id, client_secret);
        self
    }

    /// Set the request timeout
    pub fn timeout(mut self, timeout: std::time::Duration) -> Self {
        self.config = self.config.timeout(timeout);
        self
    }

    /// Set the maximum number of retries
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.config = self.config.max_retries(retries);
        self
    }

    /// Add a custom header
    pub fn custom_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.config = self.config.custom_header(key, value);
        self
    }

    /// Add multiple custom headers
    pub fn custom_headers(mut self, headers: std::collections::HashMap<String, String>) -> Self {
        self.config = self.config.custom_headers(headers);
        self
    }

    /// Set the user agent
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.config = self.config.user_agent(user_agent);
        self
    }

    /// Use a custom `reqwest` client for every request
    ///
    /// The supplied client is used as-is, so it owns all transport-level
    /// configuration — custom certificates, proxies, timeouts and user agent.
    /// Authentication, custom headers and retries are still applied by the SDK.
    pub fn reqwest_client(mut self, client: reqwest::Client) -> Self {
        self.config = self.config.reqwest_client(client);
        self
    }

    /// Build the client with validation
    pub fn build(self) -> Result<PetstoreClient, crate::error::ApiError> {
        let config = self
            .config
            .build()
            .map_err(crate::error::ApiError::Configuration)?;
        PetstoreClient::new(config)
    }
}
