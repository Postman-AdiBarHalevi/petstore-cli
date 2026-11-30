#[allow(unused_imports)]
use crate::api::types::*;
use crate::config::ClientConfig;
use crate::core::config_manager::ConfigManager;
use crate::core::HttpClient;
use crate::core::RequestOptions;
use std::sync::Arc;

pub struct PetClient {
    pub http_client: Arc<HttpClient>,
    config: Arc<ConfigManager>,
}

impl PetClient {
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

    /// Add a new pet to the store.
    ///
    /// # Arguments
    ///
    /// * `body` - Create a new pet in the store
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// Successful operation
    pub async fn add_pet(
        &self,
        body: &serde_json::Value,
        options: Option<RequestOptions>,
    ) -> Result<Pet, crate::error::ApiError> {
        let url = "/pet";

        let mut request = self.http_client.post(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        request = match options
            .as_ref()
            .and_then(|opts| opts.merge_into_body(&body))
        {
            Some(merged) => request.json(&merged),
            None => request.json(&body),
        };
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, false);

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

        let status = response.status().as_u16();
        let result: Pet =
            response
                .json()
                .await
                .map_err(|err| crate::error::ApiError::DecodeError {
                    status,
                    message: format!("{err}"),
                })?;
        Ok(result)
    }

    /// Update an existing pet.
    ///
    /// Update an existing pet by Id.
    ///
    /// # Arguments
    ///
    /// * `body` - Update an existent pet in the store
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// Successful operation
    pub async fn update_pet(
        &self,
        body: &serde_json::Value,
        options: Option<RequestOptions>,
    ) -> Result<Pet, crate::error::ApiError> {
        let url = "/pet";

        let mut request = self.http_client.put(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        request = match options
            .as_ref()
            .and_then(|opts| opts.merge_into_body(&body))
        {
            Some(merged) => request.json(&merged),
            None => request.json(&body),
        };
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, false);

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

        let status = response.status().as_u16();
        let result: Pet =
            response
                .json()
                .await
                .map_err(|err| crate::error::ApiError::DecodeError {
                    status,
                    message: format!("{err}"),
                })?;
        Ok(result)
    }

    /// Finds Pets by status.
    ///
    /// Multiple status values can be provided with comma separated strings.
    ///
    /// # Arguments
    ///
    /// * `request` - Query parameters for this request
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn find_pets_by_status(
        &self,
        request: &FindPetsByStatusQueryRequest,
        options: Option<RequestOptions>,
    ) -> Result<Vec<Pet>, crate::error::ApiError> {
        let status = request.status.clone();
        let url = "/pet/findByStatus";

        let mut request = self.http_client.get(url);
        request = request.query(&[("status", &status.to_string())]);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, false);

        self.http_client.send_json(request, options.as_ref()).await
    }

    /// Finds Pets by tags.
    ///
    /// Multiple tags can be provided with comma separated strings. Use tag1, tag2, tag3 for testing.
    ///
    /// # Arguments
    ///
    /// * `request` - Query parameters for this request
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn find_pets_by_tags(
        &self,
        request: &FindPetsByTagsQueryRequest,
        options: Option<RequestOptions>,
    ) -> Result<Vec<Pet>, crate::error::ApiError> {
        let tags = request.tags.clone();
        let url = "/pet/findByTags";

        let mut request = self.http_client.get(url);
        for item in &tags {
            request = request.query(&[("tags", &item.to_string())]);
        }
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, false);

        self.http_client.send_json(request, options.as_ref()).await
    }

    /// Find pet by ID.
    ///
    /// Returns a single pet.
    ///
    /// # Arguments
    ///
    /// * `pet_id` - ID of pet to return
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn get_pet_by_id(
        &self,
        pet_id: i64,
        options: Option<RequestOptions>,
    ) -> Result<Pet, crate::error::ApiError> {
        let url = format!("/pet/{}", pet_id);

        let mut request = self.http_client.get(url);
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                if let Some(api_key) = &opts.api_key {
                    overridden.api_key = Some(api_key.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, true);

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

        let status = response.status().as_u16();
        let result: Pet =
            response
                .json()
                .await
                .map_err(|err| crate::error::ApiError::DecodeError {
                    status,
                    message: format!("{err}"),
                })?;
        Ok(result)
    }

    /// Updates a pet in the store with form data.
    ///
    /// Updates a pet resource based on the form data.
    ///
    /// # Arguments
    ///
    /// * `pet_id` - ID of pet that needs to be updated
    /// * `request` - Query parameters for this request
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn update_pet_with_form(
        &self,
        pet_id: i64,
        request: &UpdatePetWithFormQueryRequest,
        options: Option<RequestOptions>,
    ) -> Result<Pet, crate::error::ApiError> {
        let name = request.name.clone();
        let status = request.status.clone();
        let url = format!("/pet/{}", pet_id);

        let mut request = self.http_client.post(url);
        if let Some(val) = &name {
            request = request.query(&[("name", &val.to_string())]);
        }
        if let Some(val) = &status {
            request = request.query(&[("status", &val.to_string())]);
        }
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, false);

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

        let status = response.status().as_u16();
        let result: Pet =
            response
                .json()
                .await
                .map_err(|err| crate::error::ApiError::DecodeError {
                    status,
                    message: format!("{err}"),
                })?;
        Ok(result)
    }

    /// Deletes a pet.
    ///
    /// Delete a pet.
    ///
    /// # Arguments
    ///
    /// * `pet_id` - Pet id to delete
    /// * `api_key`
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// Pet deleted
    pub async fn delete_pet(
        &self,
        pet_id: i64,
        api_key: Option<String>,
        options: Option<RequestOptions>,
    ) -> Result<(), crate::error::ApiError> {
        let url = format!("/pet/{}", pet_id);

        let mut request = self.http_client.delete(url);
        if let Some(val) = &api_key {
            request = request.header("api_key", &val.to_string());
        }
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, false);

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

    /// Uploads an image.
    ///
    /// Upload image of the pet.
    ///
    /// # Arguments
    ///
    /// * `pet_id` - ID of pet to update
    /// * `request` - Query parameters for this request
    /// * `options` - Per-call overrides
    ///
    /// # Returns
    ///
    /// successful operation
    pub async fn upload_file(
        &self,
        pet_id: i64,
        request: &UploadFileRequest,
        options: Option<RequestOptions>,
    ) -> Result<ApiResponse, crate::error::ApiError> {
        let additional_metadata = request.additional_metadata.clone();
        let body = request.body.clone();
        let url = format!("/pet/{}/uploadImage", pet_id);

        let mut request = self.http_client.post(url);
        if let Some(val) = &additional_metadata {
            request = request.query(&[("additionalMetadata", &val.to_string())]);
        }
        request = crate::core::HttpClient::apply_options(request, options.as_ref());
        if let Some(b) = body {
            request = request
                .header("Content-Type", "application/octet-stream")
                .body(b);
        }
        let config = self.config.get_pet_config();
        let config = match &options {
            Some(opts) if opts.token.is_some() || opts.api_key.is_some() => {
                let mut overridden = config.clone();
                if let Some(token) = &opts.token {
                    overridden.access_token = Some(token.clone());
                }
                overridden
            }
            _ => config,
        };
        request = crate::core::HttpClient::apply_custom_headers(request, &config);
        request = crate::core::auth::apply_auth(&config, request, true, false);

        self.http_client.send_json(request, options.as_ref()).await
    }
}
