//! Synchronous and asynchronous HTTP clients for Extended's REST `/api/v1` API built on
//! [`tidecurl_transport`] and [`xtencurl_proto`].

pub use tidecurl_transport::FailedResponse;
#[cfg(any(feature = "ureq", feature = "reqwest"))]
use tidecurl_transport::HttpClientOptions;
#[cfg(feature = "reqwest")]
use tidecurl_transport::ReqwestTransport;
#[cfg(feature = "ureq")]
use tidecurl_transport::UreqTransport;
#[cfg(feature = "serde")]
use tidecurl_transport::http_types::Response;
use tidecurl_transport::{
  AsyncHttpTransport, HttpOptionsError, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::header::CONTENT_TYPE,
};
use vitrina::View;
use xtencurl_proto::{
  ApiKey, DecodeError, EncodeError, EncodedRequest, EndpointConfigError, EndpointOptions,
  Endpoints, Network, USER_AGENT_HEADER, X_API_KEY_HEADER,
};
#[cfg(feature = "serde")]
use xtencurl_proto::{HttpOperation, JsonCodec};

/// Error returned by [`SyncHttpClient`] and [`AsyncHttpClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpClientError<E> {
  /// Extended endpoint configuration validation failed.
  #[error("invalid Extended endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// HTTP transport option or header validation failed.
  #[error("invalid HTTP client options or header: {0}")]
  Options(#[from] HttpOptionsError),

  /// Encoding the Extended HTTP operation failed before any network I/O.
  #[error("failed to encode Extended HTTP request: {0}")]
  Encode(#[from] EncodeError),

  /// The backing HTTP transport failed (DNS, TCP, TLS, timeout, or I/O error).
  #[error("HTTP transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding the HTTP response status or body failed, retaining the full [`RawHttpResponse`]
  /// alongside the [`DecodeError`] inside [`FailedResponse`].
  #[error("failed to decode Extended HTTP response: {0}")]
  Decode(#[from] FailedResponse<DecodeError>),
}

/// Converts a protocol-layer [`EncodedRequest`] into a wire-ready [`RawHttpRequest`] targeting
/// `endpoints`.
///
/// Always attaches the mandatory `User-Agent` header required by Extended's edge proxy and marks
/// any `X-Api-Key` header as sensitive so it is redacted in `Debug` output.
pub fn build_raw_request(
  endpoints: &Endpoints,
  request: EncodedRequest,
) -> Result<RawHttpRequest, HttpOptionsError> {
  let method = request.method();
  let url = request.full_url(endpoints);
  let content_type = request.content_type();
  let user_agent = request.user_agent().to_owned();
  let api_key = request.api_key().map(str::to_owned);
  let body = request.into_body();

  let mut raw = RawHttpRequest::new(method, url)
    .with_body(body)
    .try_with_header(USER_AGENT_HEADER, user_agent.as_str())?;
  if let Some(ct) = content_type {
    raw = raw.try_with_header(CONTENT_TYPE.as_str(), ct)?;
  }
  if let Some(key) = api_key {
    raw = raw.try_with_sensitive_header(X_API_KEY_HEADER, key.as_str())?;
  }
  Ok(raw)
}

/// Synchronous Extended HTTP client backed by any [`SyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct SyncHttpClient<T> {
  endpoints: Endpoints,
  api_key: Option<ApiKey>,
  transport: T,
}

impl<T> SyncHttpClient<T> {
  /// Constructs a client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      api_key: None,
      transport,
    }
  }

  /// Constructs a client targeting the official URLs of `network` using `transport`.
  #[inline]
  pub fn official(network: Network, transport: T) -> Self {
    Self::new(Endpoints::official(network), transport)
  }

  /// Validates `options` and constructs a client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches an `X-Api-Key` credential used automatically by authenticated operations.
  #[must_use]
  #[inline]
  pub fn with_api_key(mut self, api_key: ApiKey) -> Self {
    self.api_key = Some(api_key);
    self
  }

  /// Attaches an optional `X-Api-Key` credential used automatically by authenticated operations.
  #[must_use]
  #[inline]
  pub fn with_opt_api_key(mut self, api_key: Option<ApiKey>) -> Self {
    self.api_key = api_key;
    self
  }

  /// Returns the validated Extended [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns the configured [`ApiKey`], if any.
  #[inline]
  pub const fn api_key(&self) -> Option<&ApiKey> {
    self.api_key.as_ref()
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: SyncHttpTransport> SyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] synchronously and returns the raw response.
  pub fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self.transport.send(raw).map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using the default JSON codec,
  /// preserving the HTTP status, version, and headers in the returned [`Response`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode_request_for(&self.endpoints, self.api_key.as_ref())?;
    let response = self.send_encoded(encoded)?;
    Ok(response.decode_with(|raw| operation.decode_response(raw.status_code(), raw.body()))?)
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using a custom [`JsonCodec`],
  /// preserving the HTTP status, version, and headers in the returned [`Response`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded =
      operation.encode_request_for_with(codec, &self.endpoints, self.api_key.as_ref())?;
    let response = self.send_encoded(encoded)?;
    Ok(
      response
        .decode_with(|raw| operation.decode_response_with(codec, raw.status_code(), raw.body()))?,
    )
  }
}

/// Asynchronous Extended HTTP client backed by any [`AsyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct AsyncHttpClient<T> {
  endpoints: Endpoints,
  api_key: Option<ApiKey>,
  transport: T,
}

impl<T> AsyncHttpClient<T> {
  /// Constructs an async client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      api_key: None,
      transport,
    }
  }

  /// Constructs an async client targeting the official URLs of `network` using `transport`.
  #[inline]
  pub fn official(network: Network, transport: T) -> Self {
    Self::new(Endpoints::official(network), transport)
  }

  /// Validates `options` and constructs an async client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches an `X-Api-Key` credential used automatically by authenticated operations.
  #[must_use]
  #[inline]
  pub fn with_api_key(mut self, api_key: ApiKey) -> Self {
    self.api_key = Some(api_key);
    self
  }

  /// Attaches an optional `X-Api-Key` credential used automatically by authenticated operations.
  #[must_use]
  #[inline]
  pub fn with_opt_api_key(mut self, api_key: Option<ApiKey>) -> Self {
    self.api_key = api_key;
    self
  }

  /// Returns the validated Extended [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns the configured [`ApiKey`], if any.
  #[inline]
  pub const fn api_key(&self) -> Option<&ApiKey> {
    self.api_key.as_ref()
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: AsyncHttpTransport> AsyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] asynchronously and returns the raw response.
  pub async fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self
      .transport
      .send(raw)
      .await
      .map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using the default
  /// JSON codec, preserving the HTTP status, version, and headers in the returned [`Response`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode_request_for(&self.endpoints, self.api_key.as_ref())?;
    let response = self.send_encoded(encoded).await?;
    Ok(response.decode_with(|raw| operation.decode_response(raw.status_code(), raw.body()))?)
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using a custom
  /// [`JsonCodec`], preserving the HTTP status, version, and headers in the returned [`Response`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded =
      operation.encode_request_for_with(codec, &self.endpoints, self.api_key.as_ref())?;
    let response = self.send_encoded(encoded).await?;
    Ok(
      response
        .decode_with(|raw| operation.decode_response_with(codec, raw.status_code(), raw.body()))?,
    )
  }
}

/// Blocking Extended HTTP client backed by [`tidecurl_transport::UreqTransport`].
#[cfg(feature = "ureq")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub type UreqHttpClient = SyncHttpClient<UreqTransport>;

#[cfg(feature = "ureq")]
impl UreqHttpClient {
  /// Creates a blocking `ureq` client targeting Extended Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_network(Network::Mainnet)
  }

  /// Creates a blocking `ureq` client targeting Extended Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_network(Network::Testnet)
  }

  /// Creates a blocking `ureq` client targeting `network` with default transport settings.
  #[inline]
  pub fn for_network(network: Network) -> Self {
    Self::official(network, UreqTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `ureq` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = UreqTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}

/// Asynchronous Extended HTTP client backed by [`tidecurl_transport::ReqwestTransport`].
#[cfg(feature = "reqwest")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub type ReqwestHttpClient = AsyncHttpClient<ReqwestTransport>;

#[cfg(feature = "reqwest")]
impl ReqwestHttpClient {
  /// Creates an async `reqwest` client targeting Extended Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_network(Network::Mainnet)
  }

  /// Creates an async `reqwest` client targeting Extended Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_network(Network::Testnet)
  }

  /// Creates an async `reqwest` client targeting `network` with default transport settings.
  #[inline]
  pub fn for_network(network: Network) -> Self {
    Self::official(network, ReqwestTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `reqwest` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = ReqwestTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}
