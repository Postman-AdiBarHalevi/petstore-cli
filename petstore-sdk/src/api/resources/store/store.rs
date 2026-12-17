#[allow(unused_imports)]
use crate::api::types::*;
use crate::config::ClientConfig;
use crate::core::config_manager::ConfigManager;
use crate::core::HttpClient;
use crate::core::RequestOptions;
use std::sync::Arc;

pub struct StoreClient {
    pub http_client: Arc<HttpClient>,
    config: Arc<ConfigManager>,
}

impl StoreClient {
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

    /// Returns pet inventories by status
    ///
    /// Returns a map of status codes to quantities
    ///
    /// # Arguments
    ///
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn get_inventory(
        &self,
        options: Option<RequestOptions>,
    ) -> Result<std::collections::HashMap<String, i64>, crate::error::ApiError> {
        let url = "/store/inventory";

        let mut request = self.http_client.get(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_store_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(api_key) = &opts.api_key {
                    overridden.api_key = Some(api_key.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, false, true);

        self.http_client.send_json(request, options.as_ref()).await
    }

    /// Place an order for a pet
    ///
    /// Place a new order in the store
    ///
    /// # Arguments
    ///
    /// * `body`
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn place_order(
        &self,
        body: Option<&Order>,
        options: Option<RequestOptions>,
    ) -> Result<Order, crate::error::ApiError> {
        let url = "/store/order";

        let mut request = self.http_client.post(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        if let Some(b) = body {
            request = match options.as_ref().and_then(|opts| opts.merge_into_body(&b)) {
                Some(merged) => request.json(&merged),
                None => request.json(&b),
            };
        }
        let config = self.config.get_store_config();
        request = crate::core::HttpClient::apply_custom_headers(request, &config);

        self.http_client.send_json(request, options.as_ref()).await
    }

    /// Find purchase order by ID
    ///
    /// For valid response try integer IDs with value <= 5 or > 10. Other values will generate exceptions.
    ///
    /// # Arguments
    ///
    /// * `order_id` - ID of order that needs to be fetched
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn get_order_by_id(
        &self,
        order_id: i64,
        options: Option<RequestOptions>,
    ) -> Result<String, crate::error::ApiError> {
        let url = format!("/store/order/{}", order_id);

        let mut request = self.http_client.get(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_store_config();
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

    /// Delete purchase order by ID
    ///
    /// For valid response try integer IDs with value < 1000. Anything above 1000 or nonintegers will generate API errors
    ///
    /// # Arguments
    ///
    /// * `order_id` - ID of the order that needs to be deleted
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// No content is returned by this endpoint.
    pub async fn delete_order(
        &self,
        order_id: i64,
        options: Option<RequestOptions>,
    ) -> Result<(), crate::error::ApiError> {
        let url = format!("/store/order/{}", order_id);

        let mut request = self.http_client.delete(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_store_config();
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
