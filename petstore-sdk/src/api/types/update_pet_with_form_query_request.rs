pub use crate::prelude::*;

/// Query parameters for Updates a pet in the store with form data.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct UpdatePetWithFormQueryRequest {
    /// Name of pet that needs to be updated
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Status of pet that needs to be updated
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

impl UpdatePetWithFormQueryRequest {
    pub fn builder() -> UpdatePetWithFormQueryRequestBuilder {
        <UpdatePetWithFormQueryRequestBuilder as Default>::default()
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
#[non_exhaustive]
pub struct UpdatePetWithFormQueryRequestBuilder {
    name: Option<String>,
    status: Option<String>,
}

impl UpdatePetWithFormQueryRequestBuilder {
    pub fn name(mut self, value: impl Into<String>) -> Self {
        self.name = Some(value.into());
        self
    }

    pub fn status(mut self, value: impl Into<String>) -> Self {
        self.status = Some(value.into());
        self
    }

    /// Consumes the builder and constructs a [`UpdatePetWithFormQueryRequest`].
    pub fn build(self) -> Result<UpdatePetWithFormQueryRequest, BuildError> {
        Ok(UpdatePetWithFormQueryRequest {
            name: self.name,
            status: self.status,
        })
    }
}
