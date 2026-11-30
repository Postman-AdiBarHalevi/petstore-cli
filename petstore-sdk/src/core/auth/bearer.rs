use crate::config::ClientConfig;
use reqwest::RequestBuilder;

pub fn apply(config: &ClientConfig, request: RequestBuilder) -> RequestBuilder {
    if let Some(ref token) = config.access_token {
        request.header("Authorization", format!("Bearer {}", token))
    } else {
        request
    }
}
