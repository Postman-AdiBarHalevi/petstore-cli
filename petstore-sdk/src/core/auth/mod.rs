mod api_key;
mod bearer;

use crate::config::ClientConfig;
use reqwest::RequestBuilder;

pub fn apply_auth(
    config: &ClientConfig,
    mut request: RequestBuilder,
    uses_bearer: bool,
    uses_api_key: bool,
) -> RequestBuilder {
    if uses_bearer {
        request = bearer::apply(config, request);
    }
    if uses_api_key {
        request = api_key::apply(config, request);
    }
    request
}
