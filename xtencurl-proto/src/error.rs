//! Protocol encoding, response decoding, and endpoint configuration errors.

use thiserror::Error;
pub use tidecurl_utils::EndpointUrlError;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use tidecurl_utils::HttpStatusError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use tidecurl_utils::JsonError;
use vitrina::View;
#[cfg(any(feature = "std", feature = "alloc"))]
use xtencurl_types::{ApiError, EnvelopeError, ErrorCode};

/// Error returned while encoding an Extended REST or WebSocket request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error)]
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

/// Error returned while decoding an Extended REST response or WebSocket frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error)]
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
      Self::HttpStatus(http) => matches!(http.status(), 401 | 403),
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

/// Validation error returned when resolving `EndpointOptions`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid endpoint configuration for {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// The configuration field that failed validation.
  field: EndpointUrlField,
  /// Why the field value was rejected.
  #[source]
  reason: EndpointUrlError,
}
