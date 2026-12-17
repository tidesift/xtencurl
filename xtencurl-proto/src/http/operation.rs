//! Wire-ready HTTP request representation and transport-blind [`HttpOperation`] trait.

use core::fmt;
use std::string::String;

use xtencurl_types::Utf8Bytes;

#[cfg(feature = "serde")]
use crate::error::DecodeError;
#[cfg(feature = "serde")]
use crate::http::codec::{DefaultJsonCodec, JsonCodec};
use crate::{
  auth::ApiKey,
  endpoints::{Endpoints, is_valid_user_agent},
  error::EncodeError,
  http::body::EncodedBody,
  network::{DEFAULT_USER_AGENT, HttpMethod},
  rate_limit::RateLimitBucket,
};

/// Wire-ready Extended HTTP request produced by an [`HttpOperation`].
///
/// Carries everything an I/O driver (`reqwest`, `ureq`, future Sans-I/O `fulmar` adapters,
/// WASM `fetch()`, etc.) needs to execute the request:
/// - HTTP [`HttpMethod`] and percent-encoded `path_and_query`,
/// - [`EncodedBody`] and optional `Content-Type`,
/// - mandatory non-empty `User-Agent` header value (required by Extended's edge proxy),
/// - optional redacted `X-Api-Key` header value for private endpoints, and
/// - rate-limit `weight` and [`RateLimitBucket`] (`General` vs `RfqOrder`).
///
/// Its `Debug` implementation always redacts `api_key`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct EncodedRequest {
  method: HttpMethod,
  path_and_query: String,
  body: EncodedBody,
  user_agent: Utf8Bytes,
  api_key: Option<Utf8Bytes>,
  weight: u32,
  rate_limit_bucket: RateLimitBucket,
}

impl EncodedRequest {
  /// Creates a new [`EncodedRequest`] with [`DEFAULT_USER_AGENT`] and no `X-Api-Key`.
  #[inline]
  pub fn new(
    method: HttpMethod,
    path_and_query: impl Into<String>,
    body: EncodedBody,
    weight: u32,
    rate_limit_bucket: RateLimitBucket,
  ) -> Self {
    Self {
      method,
      path_and_query: path_and_query.into(),
      body,
      user_agent: Utf8Bytes::copy_from_str(DEFAULT_USER_AGENT),
      api_key: None,
      weight,
      rate_limit_bucket,
    }
  }

  /// Returns the HTTP request method.
  #[inline]
  pub const fn method(&self) -> HttpMethod {
    self.method
  }

  /// Returns the request path and percent-encoded query string (for example,
  /// `"/api/v1/info/markets?limit=50"`).
  #[inline]
  pub fn path_and_query(&self) -> &str {
    self.path_and_query.as_str()
  }

  /// Returns the encoded request body.
  #[inline]
  pub const fn body(&self) -> &EncodedBody {
    &self.body
  }

  /// Returns the raw payload bytes (empty slice for requests without a body).
  #[inline]
  pub fn body_bytes(&self) -> &[u8] {
    self.body.as_bytes()
  }

  /// Returns the `Content-Type` header value, if the request carries a body.
  #[inline]
  pub const fn content_type(&self) -> Option<&'static str> {
    self.body.content_type()
  }

  /// Returns the mandatory `User-Agent` header value.
  #[inline]
  pub fn user_agent(&self) -> &str {
    self.user_agent.as_str()
  }

  /// Returns the `X-Api-Key` header value, if attached.
  #[inline]
  pub fn api_key(&self) -> Option<&str> {
    self.api_key.as_ref().map(Utf8Bytes::as_str)
  }

  /// Returns the rate-limit weight of this request.
  #[inline]
  pub const fn weight(&self) -> u32 {
    self.weight
  }

  /// Returns the Extended server-side rate-limit bucket governing this request.
  #[inline]
  pub const fn rate_limit_bucket(&self) -> RateLimitBucket {
    self.rate_limit_bucket
  }

  /// Replaces the `User-Agent` header value after verifying it is non-empty and free of ASCII
  /// control characters.
  #[inline]
  pub fn with_user_agent(mut self, user_agent: &str) -> Result<Self, EncodeError> {
    if !is_valid_user_agent(user_agent) {
      return Err(EncodeError::InvalidUserAgent);
    }
    self.user_agent = Utf8Bytes::copy_from_str(user_agent.trim());
    Ok(self)
  }

  /// Attaches an `X-Api-Key` credential to this request.
  #[inline]
  #[must_use]
  pub fn with_api_key(mut self, api_key: &ApiKey) -> Self {
    self.api_key = Some(api_key.to_utf8_bytes());
    self
  }

  /// Resolves the full HTTP URL against `endpoints`.
  #[inline]
  pub fn full_url(&self, endpoints: &Endpoints) -> String {
    endpoints.join_rest_url(self.path_and_query.as_str())
  }

  /// Consumes `self` and returns the encoded body.
  #[inline]
  pub fn into_body(self) -> EncodedBody {
    self.body
  }
}

impl fmt::Debug for EncodedRequest {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let api_key_display = self.api_key.as_ref().map(|_| "[REDACTED]");
    f.debug_struct("EncodedRequest")
      .field("method", &self.method)
      .field("path_and_query", &self.path_and_query)
      .field("body_len", &self.body.as_bytes().len())
      .field("user_agent", &self.user_agent)
      .field("api_key", &api_key_display)
      .field("weight", &self.weight)
      .field("rate_limit_bucket", &self.rate_limit_bucket)
      .finish()
  }
}

/// Transport-blind Extended REST `/api/v1` operation.
///
/// Pairs typed request parameters with:
/// - HTTP [`METHOD`](Self::METHOD), rate-limit [`WEIGHT`](Self::WEIGHT), and
///   [`RATE_LIMIT_BUCKET`](Self::RATE_LIMIT_BUCKET),
/// - authentication requirement [`REQUIRES_AUTH`](Self::REQUIRES_AUTH),
/// - deterministic request encoding (`encode_request` / `encode_request_for`), and
/// - uniform envelope + error-quirk response decoding (`decode_response`).
pub trait HttpOperation {
  /// Typed payload decoded from a successful Extended response.
  type Response;

  /// HTTP method for this endpoint.
  const METHOD: HttpMethod;

  /// Base rate-limit request weight (typically `1`).
  const WEIGHT: u32 = 1;

  /// Rate-limit bucket governing this endpoint (`General` vs `RfqOrder`).
  const RATE_LIMIT_BUCKET: RateLimitBucket = RateLimitBucket::General;

  /// Whether this endpoint requires an `X-Api-Key` header.
  const REQUIRES_AUTH: bool = false;

  /// Encodes this operation into an [`EncodedRequest`] using a caller-provided [`JsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError>;

  /// Encodes this operation into an [`EncodedRequest`] using [`DefaultJsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[inline]
  fn encode_request(&self) -> Result<EncodedRequest, EncodeError> {
    self.encode_request_with(&DefaultJsonCodec::default())
  }

  /// Encodes this operation configured for `endpoints` and `api_key`.
  ///
  /// Copies `endpoints.user_agent()` into the request and returns [`EncodeError::MissingApiKey`]
  /// when [`REQUIRES_AUTH`](Self::REQUIRES_AUTH) is `true` and `api_key` is `None`.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[inline]
  fn encode_request_for(
    &self,
    endpoints: &Endpoints,
    api_key: Option<&ApiKey>,
  ) -> Result<EncodedRequest, EncodeError> {
    self.encode_request_for_with(&DefaultJsonCodec::default(), endpoints, api_key)
  }

  /// Encodes this operation configured for `endpoints` and `api_key` using a custom [`JsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[inline]
  fn encode_request_for_with<C: JsonCodec>(
    &self,
    codec: &C,
    endpoints: &Endpoints,
    api_key: Option<&ApiKey>,
  ) -> Result<EncodedRequest, EncodeError> {
    let mut req = self
      .encode_request_with(codec)?
      .with_user_agent(endpoints.user_agent())?;
    if Self::REQUIRES_AUTH {
      let key = api_key.ok_or(EncodeError::MissingApiKey)?;
      req = req.with_api_key(key);
    }
    Ok(req)
  }

  /// Decodes the raw HTTP response `status` and `body` using a caller-provided [`JsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  fn decode_response_with<C: JsonCodec>(
    &self,
    codec: &C,
    status: u16,
    body: &[u8],
  ) -> Result<Self::Response, DecodeError>;

  /// Decodes the raw HTTP response `status` and `body` using [`DefaultJsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[inline]
  fn decode_response(&self, status: u16, body: &[u8]) -> Result<Self::Response, DecodeError> {
    self.decode_response_with(&DefaultJsonCodec::default(), status, body)
  }
}
