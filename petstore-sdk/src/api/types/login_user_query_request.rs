pub use crate::prelude::*;

/// Query parameters for Logs user into the system.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct LoginUserQueryRequest {
    /// The user name for login
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// The password for login in clear text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

impl LoginUserQueryRequest {
    pub fn builder() -> LoginUserQueryRequestBuilder {
        <LoginUserQueryRequestBuilder as Default>::default()
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
#[non_exhaustive]
pub struct LoginUserQueryRequestBuilder {
    username: Option<String>,
    password: Option<String>,
}

impl LoginUserQueryRequestBuilder {
    pub fn username(mut self, value: impl Into<String>) -> Self {
        self.username = Some(value.into());
        self
    }

    pub fn password(mut self, value: impl Into<String>) -> Self {
        self.password = Some(value.into());
        self
    }

    /// Consumes the builder and constructs a [`LoginUserQueryRequest`].
    pub fn build(self) -> Result<LoginUserQueryRequest, BuildError> {
        Ok(LoginUserQueryRequest {
            username: self.username,
            password: self.password,
        })
    }
}
