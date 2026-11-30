pub use crate::prelude::*;

/// Request for UploadFile (body + query parameters)
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct UploadFileRequest {
    /// Additional Metadata
    #[serde(rename = "additionalMetadata")]
    #[serde(skip)]
    pub additional_metadata: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Vec<u8>>,
}

impl UploadFileRequest {
    pub fn builder() -> UploadFileRequestBuilder {
        <UploadFileRequestBuilder as Default>::default()
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
#[non_exhaustive]
pub struct UploadFileRequestBuilder {
    additional_metadata: Option<String>,
    body: Option<Vec<u8>>,
}

impl UploadFileRequestBuilder {
    pub fn additional_metadata(mut self, value: impl Into<String>) -> Self {
        self.additional_metadata = Some(value.into());
        self
    }

    pub fn body(mut self, value: Vec<u8>) -> Self {
        self.body = Some(value);
        self
    }

    /// Consumes the builder and constructs a [`UploadFileRequest`].
    pub fn build(self) -> Result<UploadFileRequest, BuildError> {
        Ok(UploadFileRequest {
            additional_metadata: self.additional_metadata,
            body: self.body,
        })
    }
}
