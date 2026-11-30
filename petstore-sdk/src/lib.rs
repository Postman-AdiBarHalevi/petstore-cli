//! # PetstoreClient
//!
//! This is a sample Pet Store Server based on the OpenAPI 3.0 specification.  You can find out more about
//! Swagger at [https://swagger.io](https://swagger.io). In the third iteration of the pet store, we've switched to the design first approach!
//! You can now help us improve the API whether it's by making changes to the definition itself or to the code.
//! That way, with time, we can improve the API in general, and expose some of the new features in OAS3.
//!
//! Some useful links:
//! - [The Pet Store repository](https://github.com/swagger-api/swagger-petstore)
//! - [The source API definition for the Pet Store](https://github.com/swagger-api/swagger-petstore/blob/master/src/main/resources/openapi.yaml)
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use petstore_sdk::{PetstoreClient, ClientConfig};
//!
//! # #[tokio::main]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let config = ClientConfig::builder()
//!     .build()?;
//! let client = PetstoreClient::new(config)?;
//! # Ok(())
//! # }
//! ```

pub mod api;
pub mod client;
pub mod config;
pub mod core;
pub mod environment;
pub mod error;
pub mod prelude;

pub use api::*;
pub use client::ApiClientBuilder;
pub use client::PetstoreClient;
pub use config::ClientConfig;
pub use config::ClientConfigBuilder;
pub use core::config_manager::ConfigManager;
pub use core::{HttpClient, RequestOptions};
pub use environment::Environment;
pub use error::ApiError;
pub use reqwest;
pub use serde_json;
