pub use crate::prelude::*;

/// Query parameters for Finds Pets by tags.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FindPetsByTagsQueryRequest {
    /// Tags to filter by
    pub tags: Vec<String>,
}

impl FindPetsByTagsQueryRequest {
    pub fn builder() -> FindPetsByTagsQueryRequestBuilder {
        <FindPetsByTagsQueryRequestBuilder as Default>::default()
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
#[non_exhaustive]
pub struct FindPetsByTagsQueryRequestBuilder {
    tags: Option<Vec<String>>,
}

impl FindPetsByTagsQueryRequestBuilder {
    pub fn tags(mut self, value: Vec<String>) -> Self {
        self.tags = Some(value);
        self
    }

    /// Consumes the builder and constructs a [`FindPetsByTagsQueryRequest`].
    /// This method will fail if any of the following fields are not set:
    /// - [`tags`](FindPetsByTagsQueryRequestBuilder::tags)
    pub fn build(self) -> Result<FindPetsByTagsQueryRequest, BuildError> {
        Ok(FindPetsByTagsQueryRequest {
            tags: self.tags.ok_or_else(|| BuildError::missing_field("tags"))?,
        })
    }
}
