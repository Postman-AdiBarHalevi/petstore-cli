use crate::config::ClientConfig;
use crate::core::RequestOptions;
use reqwest::{Client, RequestBuilder, Response};
use std::sync::RwLock;

/// What a retry is told about: the retry, the retries allowed, the status of the answer that caused it (none after a
/// network failure) and the wait before it.
#[derive(Debug, Clone, Copy)]
pub struct RetryEvent {
    pub retry: u32,
    pub of: u32,
    pub status: Option<u16>,
    pub delay: std::time::Duration,
}

/// A function the client tells each retry to, before it waits.
#[derive(Clone)]
pub struct RetryObserver(std::sync::Arc<dyn Fn(&RetryEvent) + Send + Sync>);

impl RetryObserver {
    pub fn new(observer: impl Fn(&RetryEvent) + Send + Sync + 'static) -> Self {
        Self(std::sync::Arc::new(observer))
    }
}

impl std::fmt::Debug for RetryObserver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RetryObserver")
    }
}

pub struct HttpClient {
    client: Client,
    base_url: RwLock<String>,
    max_retries: u32,
    retry_observer: Option<RetryObserver>,
}

impl HttpClient {
    pub fn new(config: ClientConfig) -> Result<Self, crate::error::ApiError> {
        let ClientConfig {
            base_url,
            timeout,
            max_retries,
            retry_observer,
            user_agent,
            reqwest_client,
            ..
        } = config;
        let client = match reqwest_client {
            Some(client) => client,
            None => {
                let client = Client::builder()
                    .user_agent(&user_agent)
                    .timeout(timeout)
                    .build()
                    .map_err(crate::error::ApiError::Network)?;
                client
            }
        };
        Ok(Self {
            client,
            base_url: RwLock::new(base_url),
            max_retries,
            retry_observer,
        })
    }

    pub fn set_base_url(&self, base_url: impl Into<String>) {
        if let Ok(mut url) = self.base_url.write() {
            *url = base_url.into();
        }
    }

    fn url(&self, path: &str) -> String {
        let base = self.base_url.read().map(|u| u.clone()).unwrap_or_default();
        format!("{}{}", base.trim_end_matches('/'), path)
    }

    pub fn get(&self, path: impl AsRef<str>) -> RequestBuilder {
        self.client.get(self.url(path.as_ref()))
    }

    pub fn post(&self, path: impl AsRef<str>) -> RequestBuilder {
        self.client.post(self.url(path.as_ref()))
    }

    pub fn put(&self, path: impl AsRef<str>) -> RequestBuilder {
        self.client.put(self.url(path.as_ref()))
    }

    pub fn delete(&self, path: impl AsRef<str>) -> RequestBuilder {
        self.client.delete(self.url(path.as_ref()))
    }

    pub async fn send_with_retry(
        &self,
        builder: RequestBuilder,
        options: Option<&RequestOptions>,
    ) -> Result<Response, reqwest::Error> {
        self.execute_with_retry(builder.build()?, options).await
    }

    pub async fn execute_with_retry(
        &self,
        request: reqwest::Request,
        options: Option<&RequestOptions>,
    ) -> Result<Response, reqwest::Error> {
        let max_retries = options
            .and_then(|o| o.max_retries)
            .unwrap_or(self.max_retries);
        let max_attempts: u32 = max_retries.saturating_add(1);
        let base_delay_ms: u64 = 150;
        let max_delay_ms: u64 = 5000;
        let backoff_factor: f64 = 2.0;
        let jitter_ms: u64 = 50;
        let max_retry_after_delay_ms: u64 = 60000;

        // Retries are gated on the configured set of HTTP methods (httpMethodsToRetry).
        // Non-idempotent methods (e.g. POST/PATCH) are excluded by default so a request
        // the server already processed is not replayed and its side effect duplicated.
        let is_retryable_method = matches!(
            request.method().as_str(),
            "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "HEAD" | "OPTIONS"
        );
        // A write that is not idempotent is retried only when the server says it never ran it,
        // and never after a network failure, unless the connection failed and nothing was sent.
        let is_idempotent_method = matches!(
            request.method().as_str(),
            "GET" | "HEAD" | "OPTIONS" | "PUT" | "DELETE"
        );

        for attempt in 0..max_attempts {
            let attempt_request = match request.try_clone() {
                Some(r) => r,
                None => return self.client.execute(request).await,
            };

            match self.client.execute(attempt_request).await {
                Ok(response) => {
                    if is_retryable_method
                        && attempt + 1 < max_attempts
                        && matches!(response.status().as_u16(), 408 | 429 | 500..=599)
                        && (is_idempotent_method || matches!(response.status().as_u16(), 408 | 429))
                    {
                        // A server-directed delay (Retry-After / X-RateLimit-Reset) takes
                        // precedence over the computed exponential backoff when present.
                        let delay =
                            match Self::retry_after_delay(&response, max_retry_after_delay_ms) {
                                Some(header_delay) => header_delay,
                                None => {
                                    let exp_delay = (base_delay_ms as f64
                                        * backoff_factor.powi(attempt as i32))
                                        as u64;
                                    // Jitter from a real (thread-local) RNG so concurrent retries de-correlate.
                                    let jitter = rand::random_range(0..jitter_ms * 2);
                                    exp_delay.saturating_add(jitter).min(max_delay_ms)
                                }
                            };
                        if let Some(observer) = &self.retry_observer {
                            (observer.0)(&RetryEvent {
                                retry: attempt + 1,
                                of: max_retries,
                                status: Some(response.status().as_u16()),
                                delay: std::time::Duration::from_millis(delay),
                            });
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                        continue;
                    }
                    return Ok(response);
                }
                Err(err) => {
                    // Transient transport failure (timeout, connection reset, DNS lookup):
                    // retry retryable methods with backoff while attempts remain, else propagate.
                    if is_retryable_method
                        && (is_idempotent_method || err.is_connect())
                        && attempt + 1 < max_attempts
                    {
                        let delay = {
                            let exp_delay =
                                (base_delay_ms as f64 * backoff_factor.powi(attempt as i32)) as u64;
                            // Jitter from a real (thread-local) RNG so concurrent retries de-correlate.
                            let jitter = rand::random_range(0..jitter_ms * 2);
                            exp_delay.saturating_add(jitter).min(max_delay_ms)
                        };
                        if let Some(observer) = &self.retry_observer {
                            (observer.0)(&RetryEvent {
                                retry: attempt + 1,
                                of: max_retries,
                                status: None,
                                delay: std::time::Duration::from_millis(delay),
                            });
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                        continue;
                    }
                    return Err(err);
                }
            }
        }

        // Unreachable: max_attempts is always >= 1, so the loop always returns.
        // Kept as the tail expression that gives the function its return type.
        self.client.execute(request).await
    }

    /// Returns the server-directed retry delay (in ms) from rate-limit response headers,
    /// honoring Retry-After (delta-seconds or HTTP-date) and, when absent, X-RateLimit-Reset
    /// (epoch seconds), clamped to `max_cap_ms`. Returns `None` when no usable header is present
    /// so the caller falls back to the computed exponential backoff.
    fn retry_after_delay(response: &Response, max_cap_ms: u64) -> Option<u64> {
        if max_cap_ms == 0 {
            return None;
        }
        let headers = response.headers();
        // retry-after-ms (milliseconds) is a non-standard but finer-grained hint some
        // APIs send (e.g. OpenAI); it takes precedence over the whole-second Retry-After.
        if let Some(ms) = headers
            .get("retry-after-ms")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.trim())
            // Strict delta format (\d+(\.\d+)?) — no sign/exponent, matching
            // Retry-After parsing and the other SDKs so every language agrees.
            .filter(|v| {
                let digits =
                    |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
                match v.split_once('.') {
                    Some((int_part, frac)) => digits(int_part) && digits(frac),
                    None => digits(v),
                }
            })
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|ms| *ms >= 0.0)
        {
            // A huge value parses to f64::INFINITY, which saturates to u64::MAX
            // on the cast and is then clamped to the cap (parity with the other SDKs).
            return Some((ms as u64).min(max_cap_ms));
        }
        let seconds = headers
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(Self::parse_retry_after)
            .or_else(|| {
                // X-RateLimit-Reset is epoch seconds; an already-elapsed window is
                // stale, so fall back to backoff (unlike an elapsed Retry-After).
                headers
                    .get("x-ratelimit-reset")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<f64>().ok())
                    .filter(|epoch| epoch.is_finite())
                    .and_then(|epoch| {
                        // Float subtraction (like the reference impl) avoids any
                        // integer overflow panic on a malformed/huge epoch value.
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs_f64();
                        let delta = epoch - now;
                        if delta > 0.0 {
                            Some(delta)
                        } else {
                            None
                        }
                    })
            })?;
        // The f64->u64 cast saturates (never panics) and the following .min(cap)
        // clamps it, so an HTTP-date far in the future is bounded, not overflowing.
        let ms = (seconds * 1000.0).max(0.0) as u64;
        Some(ms.min(max_cap_ms))
    }

    /// Parses a Retry-After header value: integer/float delta-seconds, or an HTTP-date
    /// (a past date yields 0). Returns the delay in seconds, or `None` if unparseable.
    fn parse_retry_after(value: &str) -> Option<f64> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return None;
        }
        // Delta-seconds: digits with an optional single fractional part (\d+(\.\d+)?).
        let (int_part, frac_part) = match trimmed.split_once('.') {
            Some((i, f)) => (i, Some(f)),
            None => (trimmed, None),
        };
        let frac_is_digits = match frac_part {
            None => true,
            Some(f) => !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()),
        };
        let is_delta =
            !int_part.is_empty() && int_part.bytes().all(|b| b.is_ascii_digit()) && frac_is_digits;
        if is_delta {
            return trimmed.parse::<f64>().ok().map(|s| s.max(0.0));
        }
        // HTTP-date: seconds until that instant (a past date -> 0).
        match httpdate::parse_http_date(trimmed) {
            Ok(when) => Some(
                when.duration_since(std::time::SystemTime::now())
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0),
            ),
            Err(_) => None,
        }
    }

    /// Applies what the caller asked of this one call: headers, query parameters and a timeout.
    pub fn apply_options(
        request: RequestBuilder,
        options: Option<&crate::core::RequestOptions>,
    ) -> RequestBuilder {
        let Some(opts) = options else { return request };
        let mut request = request;
        for (key, value) in &opts.additional_headers {
            request = request.header(key.as_str(), value.as_str());
        }
        for (key, value) in &opts.additional_query_params {
            request = request.query(&[(key.as_str(), value.as_str())]);
        }
        if let Some(timeout_seconds) = opts.timeout_seconds {
            request = request.timeout(std::time::Duration::from_secs(timeout_seconds));
        }
        request
    }

    /// Adds the headers the client was configured to send with every request.
    pub fn apply_custom_headers(request: RequestBuilder, config: &ClientConfig) -> RequestBuilder {
        config
            .custom_headers
            .iter()
            .fold(request, |request, (key, value)| {
                request.header(key.as_str(), value.as_str())
            })
    }

    /// Sends the request with retries and reads the JSON of the response as `R`. A status that is not a success is the
    /// API's error, and an empty body is the default of `R`.
    pub async fn send_json<R: serde::de::DeserializeOwned + Default>(
        &self,
        request: RequestBuilder,
        options: Option<&crate::core::RequestOptions>,
    ) -> Result<R, crate::error::ApiError> {
        let response = self.send_checked(request, options).await?;
        let (status, body) = Self::read_body(response).await?;
        let body = body.as_ref();
        if body.is_empty() {
            return Ok(R::default());
        }
        Self::decode(status, body)
    }

    /// Like `send_json`, for a response that may have no content: an empty body is `None`.
    pub async fn send_json_optional<R: serde::de::DeserializeOwned>(
        &self,
        request: RequestBuilder,
        options: Option<&crate::core::RequestOptions>,
    ) -> Result<Option<R>, crate::error::ApiError> {
        let response = self.send_checked(request, options).await?;
        let (status, body) = Self::read_body(response).await?;
        let body = body.as_ref();
        if body.is_empty() {
            return Ok(None);
        }
        Self::decode(status, body).map(Some)
    }

    async fn send_checked(
        &self,
        request: RequestBuilder,
        options: Option<&crate::core::RequestOptions>,
    ) -> Result<Response, crate::error::ApiError> {
        let response = self.send_with_retry(request, options).await?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(crate::error::ApiError::from_response(
                status,
                Some(body.as_str()),
            ));
        }
        Ok(response)
    }

    async fn read_body(response: Response) -> Result<(u16, impl AsRef<[u8]>), reqwest::Error> {
        let status = response.status().as_u16();
        Ok((status, response.bytes().await?))
    }

    fn decode<R: serde::de::DeserializeOwned>(
        status: u16,
        body: &[u8],
    ) -> Result<R, crate::error::ApiError> {
        serde_json::from_slice(body).map_err(|err| crate::error::ApiError::DecodeError {
            status,
            message: format!("{err}"),
        })
    }
}
