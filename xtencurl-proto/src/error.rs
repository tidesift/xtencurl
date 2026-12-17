//! Protocol encoding, response decoding, and endpoint configuration errors.

#[cfg(any(feature = "std", feature = "alloc"))]
use core::fmt;

use thiserror::Error;
use vitrina::View;
#[cfg(any(feature = "std", feature = "alloc"))]
use xtencurl_types::{ApiError, EnvelopeError, ErrorCode, Utf8Bytes};

/// Error produced while serializing or deserializing JSON payloads.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
#[derive(Debug, Error)]
#[error(transparent)]
pub struct JsonError(#[from] serde_json::Error);

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
impl JsonError {
  /// Returns the 1-based line number where parsing failed, if available.
  #[inline]
  pub fn line(&self) -> usize {
    self.0.line()
  }

  /// Returns the 1-based column number where parsing failed, if available.
  #[inline]
  pub fn column(&self) -> usize {
    self.0.column()
  }

  /// Returns `true` if the error was caused by unexpected end-of-input.
  #[inline]
  pub fn is_eof(&self) -> bool {
    self.0.is_eof()
  }

  /// Returns `true` if the input was syntactically invalid JSON.
  #[inline]
  pub fn is_syntax(&self) -> bool {
    self.0.is_syntax()
  }

  /// Returns `true` if the JSON syntax was valid but did not match the target schema.
  #[inline]
  pub fn is_data(&self) -> bool {
    self.0.is_data()
  }

  /// Returns `true` if an underlying I/O error occurred while reading or writing JSON.
  #[inline]
  pub fn is_io(&self) -> bool {
    self.0.is_io()
  }
}

/// Error returned while encoding an Extended REST or WebSocket request.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum EncodeError {
  /// Serializing a JSON request body or WebSocket frame failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("JSON encoding error: {0}")]
  Json(#[from] JsonError),
  /// A request was configured with an empty or control-character `User-Agent` header.
  #[error("User-Agent header must be non-empty and contain no control characters")]
  InvalidUserAgent,
  /// A private endpoint or authenticated stream was invoked without an `X-Api-Key` credential.
  #[error("private Extended endpoint requires an X-Api-Key credential")]
  MissingApiKey,
  /// A `POST /api/v1/user/order/massCancel` request omitted all filter criteria (rejected with `1147`).
  #[error("mass cancel request requires at least one filter criterion or cancel_all = true")]
  EmptyMassCancelFilter,
  /// A WebSocket v2 order book selector combined `rfqOnly: true` with `depth: "1"`.
  #[error("WS v2 orderbooks selector with rfqOnly = true requires depth = \"full\"")]
  InvalidOrderBookSelector,
  /// A caller-supplied request parameter failed protocol validation.
  #[error("invalid request parameter: {0}")]
  InvalidParameter(&'static str),
}

/// Non-success HTTP response that did not contain a structured Extended JSON error envelope.
///
/// Extended produces empty 0-byte bodies on HTTP 401 unauthorized responses and HTML error pages
/// on HTTP 403 edge-proxy rejections (for example, when `User-Agent` is missing).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct HttpStatusError {
  /// HTTP status code returned by the server or edge proxy.
  status: u16,
  /// Raw UTF-8 (lossy) response body, which may be empty.
  #[view(get(const = false))]
  body: Utf8Bytes,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl HttpStatusError {
  /// Creates an [`HttpStatusError`] from `status` and raw response body bytes.
  #[inline]
  pub fn from_bytes(status: u16, body: &[u8]) -> Self {
    let text = match core::str::from_utf8(body) {
      Ok(s) => Utf8Bytes::copy_from_str(s),
      Err(_) => crate::utf8_from_string(std::string::String::from_utf8_lossy(body).into_owned()),
    };
    Self { status, body: text }
  }

  /// Creates an [`HttpStatusError`] from `status` and a UTF-8 body string.
  #[inline]
  pub fn new(status: u16, body: impl Into<Utf8Bytes>) -> Self {
    Self {
      status,
      body: body.into(),
    }
  }

  /// Returns `true` if the body is empty (such as Extended's HTTP 401 unauthorized response).
  #[inline]
  pub fn is_empty_body(&self) -> bool {
    self.body.is_empty()
  }

  /// Returns `true` if `status == 401`.
  #[inline]
  pub const fn is_unauthorized(&self) -> bool {
    self.status == 401
  }

  /// Returns `true` if `status == 403`.
  #[inline]
  pub const fn is_forbidden(&self) -> bool {
    self.status == 403
  }

  /// Returns `true` if `status == 429`.
  #[inline]
  pub const fn is_rate_limited(&self) -> bool {
    self.status == 429
  }

  /// Returns `true` if `status == 451` (unavailable for legal / regional restrictions).
  #[inline]
  pub const fn is_legal_restriction(&self) -> bool {
    self.status == 451
  }

  /// Returns `true` if `status` is in `400..=499`.
  #[inline]
  pub const fn is_client_error(&self) -> bool {
    self.status >= 400 && self.status < 500
  }

  /// Returns `true` if `status` is in `500..=599`.
  #[inline]
  pub const fn is_server_error(&self) -> bool {
    self.status >= 500 && self.status < 600
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Display for HttpStatusError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if self.body.is_empty() {
      write!(f, "HTTP {} with empty response body", self.status)
    } else {
      write!(f, "HTTP {}: {}", self.status, self.body.as_str())
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl core::error::Error for HttpStatusError {}

/// Error returned while decoding an Extended REST response or WebSocket frame.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DecodeError {
  /// Deserializing a JSON payload failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("JSON decoding error: {0}")]
  Json(#[from] JsonError),
  /// The Extended REST envelope reported `status: "ERROR"` or omitted a required `data` field.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error(transparent)]
  Envelope(#[from] EnvelopeError),
  /// Non-2xx HTTP response without a parseable Extended JSON error envelope (e.g. 401 empty body
  /// or 403 edge proxy HTML).
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error(transparent)]
  HttpStatus(#[from] HttpStatusError),
  /// A structurally valid frame did not match the expected protocol variant or invariant.
  #[error("unexpected Extended protocol response: {0}")]
  UnexpectedResponse(&'static str),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl DecodeError {
  /// Returns the structured Extended [`ApiError`] if this error came from an `"ERROR"` envelope.
  #[inline]
  pub const fn api_error(&self) -> Option<&ApiError> {
    match self {
      Self::Envelope(EnvelopeError::Api(err)) => Some(err),
      _ => None,
    }
  }

  /// Returns the Extended [`ErrorCode`] if a structured API error was decoded.
  #[inline]
  pub const fn error_code(&self) -> Option<ErrorCode> {
    match self.api_error() {
      Some(err) => Some(err.code()),
      None => None,
    }
  }

  /// Returns `true` if this error indicates rate limiting or gateway overload (HTTP 429, or
  /// Extended codes `429`, `1155`, `1950`).
  #[inline]
  pub const fn is_rate_limited(&self) -> bool {
    match self {
      Self::Envelope(EnvelopeError::Api(err)) => err.code().is_rate_limit(),
      Self::HttpStatus(http) => http.is_rate_limited(),
      _ => false,
    }
  }

  /// Returns `true` if this error indicates an authentication, `User-Agent`, or Stark signature
  /// rejection.
  #[inline]
  pub const fn is_auth_error(&self) -> bool {
    match self {
      Self::Envelope(EnvelopeError::Api(err)) => err.code().is_auth_error(),
      Self::HttpStatus(http) => http.is_unauthorized() || http.is_forbidden(),
      _ => false,
    }
  }
}

/// Identifies which endpoint configuration field failed validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
pub enum EndpointUrlField {
  /// REST API base URL override.
  #[view(str = "rest_base_url")]
  RestBaseUrl,
  /// WebSocket host URL override (used for WS v1 path joins).
  #[view(str = "ws_host_url")]
  WsHostUrl,
  /// WebSocket v2 JSON-RPC URL override.
  #[view(str = "ws_v2_rpc_url")]
  WsV2RpcUrl,
  /// Mandatory `User-Agent` header value.
  #[view(str = "user_agent")]
  UserAgent,
}

/// Explains why an endpoint URL or header override failed validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
pub enum InvalidEndpointUrlReason {
  /// Value was empty or whitespace-only.
  #[view(str = "value is empty")]
  Empty,
  /// URL scheme was missing or not allowed for the field (`http`/`https` vs `ws`/`wss`).
  #[view(str = "unsupported URL scheme")]
  UnsupportedScheme,
  /// URL did not include a non-empty host authority.
  #[view(str = "missing URL host")]
  MissingHost,
  /// Value contained ASCII control characters or disallowed whitespace.
  #[view(str = "contains invalid characters")]
  InvalidCharacters,
  /// Base URL contained a query string or fragment where only an origin/path base is valid.
  #[view(str = "unexpected query string or fragment")]
  UnexpectedQueryOrFragment,
}

/// Validation error returned when resolving `EndpointOptions`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid endpoint configuration for {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// The configuration field that failed validation.
  field: EndpointUrlField,
  /// Why the field value was rejected.
  reason: InvalidEndpointUrlReason,
}
