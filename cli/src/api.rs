//! The SDK as the commands see it: one method per command, which takes what the SDK method takes and gives back JSON.

use petstore_sdk::{
    FindPetsByStatusQueryRequest, FindPetsByTagsQueryRequest, LoginUserQueryRequest, Order,
    UpdatePetWithFormQueryRequest, UploadFileRequest,
};

use crate::error::CliError;

#[allow(async_fn_in_trait)]
pub trait Api {
    async fn pet_add(&self, body: &serde_json::Value) -> Result<serde_json::Value, CliError>;
    async fn pet_update(&self, body: &serde_json::Value) -> Result<serde_json::Value, CliError>;
    async fn pet_find_pets_by_status(
        &self,
        request: &FindPetsByStatusQueryRequest,
    ) -> Result<serde_json::Value, CliError>;
    async fn pet_find_pets_by_tags(
        &self,
        request: &FindPetsByTagsQueryRequest,
    ) -> Result<serde_json::Value, CliError>;
    async fn pet_get_pet_by_id(&self, pet_id: i64) -> Result<serde_json::Value, CliError>;
    async fn pet_update_pet_with_form(
        &self,
        pet_id: i64,
        request: &UpdatePetWithFormQueryRequest,
    ) -> Result<serde_json::Value, CliError>;
    async fn pet_delete(
        &self,
        pet_id: i64,
        api_key_2: Option<String>,
    ) -> Result<serde_json::Value, CliError>;
    async fn pet_upload_file(
        &self,
        pet_id: i64,
        request: &UploadFileRequest,
    ) -> Result<serde_json::Value, CliError>;
    async fn store_get_inventory(&self) -> Result<serde_json::Value, CliError>;
    async fn store_place_order(&self, body: Option<&Order>) -> Result<serde_json::Value, CliError>;
    async fn store_get_order_by_id(&self, order_id: i64) -> Result<serde_json::Value, CliError>;
    async fn store_delete_order(&self, order_id: i64) -> Result<serde_json::Value, CliError>;
    async fn user_create(
        &self,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CliError>;
    async fn user_create_users_with_list_input(
        &self,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CliError>;
    async fn user_login(&self, request: &LoginUserQueryRequest) -> Result<String, CliError>;
    async fn user_logout(&self) -> Result<serde_json::Value, CliError>;
    async fn user_get_user_by_name(&self, username: &str) -> Result<serde_json::Value, CliError>;
    async fn user_update(
        &self,
        username: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CliError>;
    async fn user_delete(&self, username: &str) -> Result<serde_json::Value, CliError>;
}

impl Api for crate::Client {
    async fn pet_add(&self, body: &serde_json::Value) -> Result<serde_json::Value, CliError> {
        let response = self.pet.add_pet(body, None).await.map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn pet_update(&self, body: &serde_json::Value) -> Result<serde_json::Value, CliError> {
        let response = self
            .pet
            .update_pet(body, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn pet_find_pets_by_status(
        &self,
        request: &FindPetsByStatusQueryRequest,
    ) -> Result<serde_json::Value, CliError> {
        let response = self
            .pet
            .find_pets_by_status(request, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn pet_find_pets_by_tags(
        &self,
        request: &FindPetsByTagsQueryRequest,
    ) -> Result<serde_json::Value, CliError> {
        let response = self
            .pet
            .find_pets_by_tags(request, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn pet_get_pet_by_id(&self, pet_id: i64) -> Result<serde_json::Value, CliError> {
        let response = self
            .pet
            .get_pet_by_id(pet_id, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn pet_update_pet_with_form(
        &self,
        pet_id: i64,
        request: &UpdatePetWithFormQueryRequest,
    ) -> Result<serde_json::Value, CliError> {
        let response = self
            .pet
            .update_pet_with_form(pet_id, request, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn pet_delete(
        &self,
        pet_id: i64,
        api_key_2: Option<String>,
    ) -> Result<serde_json::Value, CliError> {
        self.pet
            .delete_pet(pet_id, api_key_2, None)
            .await
            .map_err(CliError::from)?;
        Ok(serde_json::Value::Null)
    }

    async fn pet_upload_file(
        &self,
        pet_id: i64,
        request: &UploadFileRequest,
    ) -> Result<serde_json::Value, CliError> {
        let response = self
            .pet
            .upload_file(pet_id, request, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn store_get_inventory(&self) -> Result<serde_json::Value, CliError> {
        let response = self
            .store
            .get_inventory(None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn store_place_order(&self, body: Option<&Order>) -> Result<serde_json::Value, CliError> {
        let response = self
            .store
            .place_order(body, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn store_get_order_by_id(&self, order_id: i64) -> Result<serde_json::Value, CliError> {
        let response = self
            .store
            .get_order_by_id(order_id, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn store_delete_order(&self, order_id: i64) -> Result<serde_json::Value, CliError> {
        self.store
            .delete_order(order_id, None)
            .await
            .map_err(CliError::from)?;
        Ok(serde_json::Value::Null)
    }

    async fn user_create(
        &self,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CliError> {
        let response = self
            .user
            .create_user(body, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn user_create_users_with_list_input(
        &self,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CliError> {
        let response = self
            .user
            .create_users_with_list_input(body, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn user_login(&self, request: &LoginUserQueryRequest) -> Result<String, CliError> {
        self.user
            .login_user(request, None)
            .await
            .map_err(CliError::from)
    }

    async fn user_logout(&self) -> Result<serde_json::Value, CliError> {
        self.user.logout_user(None).await.map_err(CliError::from)?;
        Ok(serde_json::Value::Null)
    }

    async fn user_get_user_by_name(&self, username: &str) -> Result<serde_json::Value, CliError> {
        let response = self
            .user
            .get_user_by_name(username, None)
            .await
            .map_err(CliError::from)?;
        serde_json::to_value(response).map_err(CliError::from)
    }

    async fn user_update(
        &self,
        username: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CliError> {
        self.user
            .update_user(username, body, None)
            .await
            .map_err(CliError::from)?;
        Ok(serde_json::Value::Null)
    }

    async fn user_delete(&self, username: &str) -> Result<serde_json::Value, CliError> {
        self.user
            .delete_user(username, None)
            .await
            .map_err(CliError::from)?;
        Ok(serde_json::Value::Null)
    }
}
