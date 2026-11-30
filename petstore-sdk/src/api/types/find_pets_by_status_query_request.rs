pub use crate::prelude::*;

/// Query parameters for Finds Pets by status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FindPetsByStatusQueryRequest {
    /// Status values that need to be considered for filter
    pub status: FindPetsByStatusStatus,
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
    /// This method will fail if any of the following fields are not set:
    /// - [`status`](FindPetsByStatusQueryRequestBuilder::status)
    pub fn build(self) -> Result<FindPetsByStatusQueryRequest, BuildError> {
        Ok(FindPetsByStatusQueryRequest {
            status: self
                .status
                .ok_or_else(|| BuildError::missing_field("status"))?,
        })
    }
}
