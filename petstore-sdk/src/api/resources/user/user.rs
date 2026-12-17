#[allow(unused_imports)]
use crate::api::types::*;
use crate::config::ClientConfig;
use crate::core::config_manager::ConfigManager;
use crate::core::HttpClient;
use crate::core::RequestOptions;
use std::sync::Arc;

pub struct UserClient {
    pub http_client: Arc<HttpClient>,
    config: Arc<ConfigManager>,
}

impl UserClient {
    /// Builds a standalone client from a configuration of its own.
    ///
    /// A client reached through the root client shares that client's
    /// configuration, so a later `set_access_token` reaches it; one built here
    /// owns its configuration outright and is unaffected by the root client.
    pub fn new(config: ClientConfig) -> Result<Self, crate::error::ApiError> {
        let http_client = Arc::new(HttpClient::new(config.clone())?);
        let config_manager = Arc::new(ConfigManager::new(config));
        Ok(Self::with_shared(http_client, config_manager))
    }

    pub(crate) fn with_shared(http_client: Arc<HttpClient>, config: Arc<ConfigManager>) -> Self {
        Self {
            http_client,
            config,
        }
    }

    /// Create user
    ///
    /// This can only be done by the logged in user.
    ///
    /// # Arguments
    ///
    /// * `body` - Created user object
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// No content is returned by this endpoint.
    pub async fn create_user(
        &self,
        body: Option<&serde_json::Value>,
        options: Option<RequestOptions>,
    ) -> Result<(), crate::error::ApiError> {
        let url = "/user";

        let mut request = self.http_client.post(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        if let Some(b) = body {
            request = match options.as_ref().and_then(|opts| opts.merge_into_body(&b)) {
                Some(merged) => request.json(&merged),
                None => request.json(&b),
            };
        }
        let config = self.config.get_user_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        let response = self
            .http_client
            .send_with_retry(request, options.as_ref())
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }

        let _ = response;
        Ok(())
    }

    /// Creates list of users with given input array
    ///
    /// # Arguments
    ///
    /// * `body`
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// Successful operation
    pub async fn create_users_with_list_input(
        &self,
        body: Option<&serde_json::Value>,
        options: Option<RequestOptions>,
    ) -> Result<String, crate::error::ApiError> {
        let url = "/user/createWithList";

        let mut request = self.http_client.post(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        if let Some(b) = body {
            request = match options.as_ref().and_then(|opts| opts.merge_into_body(&b)) {
                Some(merged) => request.json(&merged),
                None => request.json(&b),
            };
        }
        let config = self.config.get_user_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        let response = self
            .http_client
            .send_with_retry(request, options.as_ref())
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }

        let result = response.text().await?;
        Ok(result)
    }

    /// Logs user into the system
    ///
    /// # Arguments
    ///
    /// * `request` - Query parameters for this request
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn login_user(
        &self,
        request: &LoginUserQueryRequest,
        options: Option<RequestOptions>,
    ) -> Result<String, crate::error::ApiError> {
        let username = request.username.clone();
        let password = request.password.clone();
        let url = "/user/login";

        let mut request = self.http_client.get(url);
        if let Some(val) = &username {
            request = request.query(&[("username", &val.to_string())]);
        }
        if let Some(val) = &password {
            request = request.query(&[("password", &val.to_string())]);
        }
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_user_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        let response = self
            .http_client
            .send_with_retry(request, options.as_ref())
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }

        let result = response.text().await?;
        Ok(result)
    }

    /// Logs out current logged in user session
    ///
    /// # Arguments
    ///
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// No content is returned by this endpoint.
    pub async fn logout_user(
        &self,
        options: Option<RequestOptions>,
    ) -> Result<(), crate::error::ApiError> {
        let url = "/user/logout";

        let mut request = self.http_client.get(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_user_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        let response = self
            .http_client
            .send_with_retry(request, options.as_ref())
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }

        let _ = response;
        Ok(())
    }

    /// Get user by user name
    ///
    /// # Arguments
    ///
    /// * `username` - The name that needs to be fetched. Use user1 for testing.
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn get_user_by_name(
        &self,
        username: &str,
        options: Option<RequestOptions>,
    ) -> Result<String, crate::error::ApiError> {
        let url = format!("/user/{}", username);

        let mut request = self.http_client.get(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_user_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        let response = self
            .http_client
            .send_with_retry(request, options.as_ref())
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }

        let result = response.text().await?;
        Ok(result)
    }

    /// Update user
    ///
    /// This can only be done by the logged in user.
    ///
    /// # Arguments
    ///
    /// * `username` - name that needs to be updated
    /// * `body` - Update an existent user in the store
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// No content is returned by this endpoint.
    pub async fn update_user(
        &self,
        username: &str,
        body: Option<&serde_json::Value>,
        options: Option<RequestOptions>,
    ) -> Result<(), crate::error::ApiError> {
        let url = format!("/user/{}", username);

        let mut request = self.http_client.put(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        if let Some(b) = body {
            request = match options.as_ref().and_then(|opts| opts.merge_into_body(&b)) {
                Some(merged) => request.json(&merged),
                None => request.json(&b),
            };
        }
        let config = self.config.get_user_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        let response = self
            .http_client
            .send_with_retry(request, options.as_ref())
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }

        let _ = response;
        Ok(())
    }

    /// Delete user
    ///
    /// This can only be done by the logged in user.
    ///
    /// # Arguments
    ///
    /// * `username` - The name that needs to be deleted
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// No content is returned by this endpoint.
    pub async fn delete_user(
        &self,
        username: &str,
        options: Option<RequestOptions>,
    ) -> Result<(), crate::error::ApiError> {
        let url = format!("/user/{}", username);

        let mut request = self.http_client.delete(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_user_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        let response = self
            .http_client
            .send_with_retry(request, options.as_ref())
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }

        let _ = response;
        Ok(())
    }
}
