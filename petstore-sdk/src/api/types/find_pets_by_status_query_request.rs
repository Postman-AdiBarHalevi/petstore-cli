pub use crate::prelude::*;

/// Query parameters for Finds Pets by status
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct FindPetsByStatusQueryRequest {
    /// Status values that need to be considered for filter
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<FindPetsByStatusStatus>,
}

impl FindPetsByStatusQueryRequest {
    pub fn builder() -> FindPetsByStatusQueryRequestBuilder {
        <FindPetsByStatusQueryRequestBuilder as Default>::default()
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
#[non_exhaustive]
pub struct FindPetsByStatusQueryRequestBuilder {
    status: Option<FindPetsByStatusStatus>,
}

impl FindPetsByStatusQueryRequestBuilder {
    pub fn status(mut self, value: FindPetsByStatusStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Consumes the builder and constructs a [`FindPetsByStatusQueryRequest`].
    pub fn build(self) -> Result<FindPetsByStatusQueryRequest, BuildError> {
        Ok(FindPetsByStatusQueryRequest {
            status: self.status,
        })
    }
}
