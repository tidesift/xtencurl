//! Configurable and validated endpoint URLs and mandatory `User-Agent` settings for Extended built
//! on `tidecurl_utils::ValidatedEndpoint`.

use std::string::String;

pub use tidecurl_utils::ValidatedEndpoint;
use vitrina::View;
use xtencurl_types::{Utf8Bytes, ws::v1::WsV1Stream};

use crate::{
  error::{EndpointConfigError, EndpointUrlError, EndpointUrlField},
  network::{DEFAULT_USER_AGENT, Network, StarknetDomainInfo},
};

fn validate_http_base(
  raw: &str,
  field: EndpointUrlField,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_http_base(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

fn validate_ws_base(
  raw: &str,
  field: EndpointUrlField,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  let ep =
    ValidatedEndpoint::parse_ws(raw).map_err(|reason| EndpointConfigError::new(field, reason))?;
  if ep.as_endpoint_ref().query().is_some() {
    return Err(EndpointConfigError::new(
      field,
      EndpointUrlError::QueryNotAllowed,
    ));
  }
  let normalized = ep.as_str().trim_end_matches('/');
  ValidatedEndpoint::parse_ws(normalized).map_err(|reason| EndpointConfigError::new(field, reason))
}

fn validate_ws(
  raw: &str,
  field: EndpointUrlField,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_ws(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

/// Unvalidated Extended endpoint and client-header configuration options.
///
/// Defaults to [`Network::Mainnet`] and [`DEFAULT_USER_AGENT`]. Callers may override any subset of
/// the REST, WebSocket host, WebSocket v2 RPC, or `User-Agent` values (for mock servers, regional
/// proxies, or custom user agents) and call [`resolve`](Self::resolve) to validate them up front.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(get(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EndpointOptions {
  /// Logical Extended network providing canonical defaults and SNIP-12 domain info.
  #[view(get(const))]
  network: Network,
  /// Optional REST API base URL override (`http://` or `https://`, no query/fragment).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rest_base_url: Option<String>,
  /// Optional WebSocket host base URL override (`ws://` or `wss://`, no query/fragment) used to
  /// assemble WS v1 stream URLs (`/stream.extended.exchange/v1/...`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ws_host_url: Option<String>,
  /// Optional WebSocket v2 JSON-RPC URL override (`ws://` or `wss://`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ws_v2_rpc_url: Option<String>,
  /// Optional `User-Agent` header override (defaults to [`DEFAULT_USER_AGENT`]).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  user_agent: Option<String>,
}

impl EndpointOptions {
  /// Creates options targeting the canonical Extended URLs for `network`.
  #[inline]
  pub const fn official(network: Network) -> Self {
    Self {
      network,
      rest_base_url: None,
      ws_host_url: None,
      ws_v2_rpc_url: None,
      user_agent: None,
    }
  }

  /// Validates all overrides and produces resolved [`Endpoints`].
  pub fn resolve(&self) -> Result<Endpoints, EndpointConfigError> {
    let rest = match self.rest_base_url.as_deref() {
      Some(url) => validate_http_base(url, EndpointUrlField::RestBaseUrl)?,
      None => validate_http_base(self.network.rest_base_url(), EndpointUrlField::RestBaseUrl)?,
    };
    let ws_host = match self.ws_host_url.as_deref() {
      Some(url) => validate_ws_base(url, EndpointUrlField::WsHostUrl)?,
      None => validate_ws_base(self.network.ws_host_url(), EndpointUrlField::WsHostUrl)?,
    };
    let ws_v2_rpc = match self.ws_v2_rpc_url.as_deref() {
      Some(url) => validate_ws(url, EndpointUrlField::WsV2RpcUrl)?,
      None => validate_ws(self.network.ws_v2_rpc_url(), EndpointUrlField::WsV2RpcUrl)?,
    };
    let user_agent = match self.user_agent.as_deref() {
      Some(ua) => normalize_user_agent(ua)?,
      None => Utf8Bytes::copy_from_str(DEFAULT_USER_AGENT),
    };

    Ok(Endpoints {
      network: self.network,
      rest,
      ws_host,
      ws_v2_rpc,
      user_agent,
    })
  }
}

/// Validated, ready-to-use Extended REST, WebSocket v1, WebSocket v2, and `User-Agent` endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoints {
  network: Network,
  rest: ValidatedEndpoint,
  ws_host: ValidatedEndpoint,
  ws_v2_rpc: ValidatedEndpoint,
  user_agent: Utf8Bytes,
}

impl Endpoints {
  /// Creates resolved endpoints for the canonical Extended URLs of `network`.
  #[inline]
  pub fn official(network: Network) -> Self {
    Self {
      network,
      rest: ValidatedEndpoint::parse_http_base(network.rest_base_url())
        .expect("official Extended REST URL is valid"),
      ws_host: ValidatedEndpoint::parse_ws(network.ws_host_url())
        .expect("official Extended WS host URL is valid"),
      ws_v2_rpc: ValidatedEndpoint::parse_ws(network.ws_v2_rpc_url())
        .expect("official Extended WS v2 RPC URL is valid"),
      user_agent: Utf8Bytes::copy_from_str(DEFAULT_USER_AGENT),
    }
  }

  /// Returns the target Extended [`Network`].
  #[inline]
  pub const fn network(&self) -> Network {
    self.network
  }

  /// Returns the validated REST API [`ValidatedEndpoint`].
  #[inline]
  pub const fn rest_endpoint(&self) -> &ValidatedEndpoint {
    &self.rest
  }

  /// Returns the validated WebSocket host [`ValidatedEndpoint`].
  #[inline]
  pub const fn ws_host_endpoint(&self) -> &ValidatedEndpoint {
    &self.ws_host
  }

  /// Returns the validated WebSocket v2 JSON-RPC [`ValidatedEndpoint`].
  #[inline]
  pub const fn ws_v2_rpc_endpoint(&self) -> &ValidatedEndpoint {
    &self.ws_v2_rpc
  }

  /// Returns the validated REST API base URL (no trailing slash).
  #[inline]
  pub fn rest_base_url(&self) -> &str {
    self.rest.as_str()
  }

  /// Returns the validated WebSocket host base URL (no trailing slash).
  #[inline]
  pub fn ws_host_url(&self) -> &str {
    self.ws_host.as_str()
  }

  /// Returns the validated WebSocket v2 JSON-RPC 2.0 URL.
  #[inline]
  pub fn ws_v2_rpc_url(&self) -> &str {
    self.ws_v2_rpc.as_str()
  }

  /// Returns the validated non-empty `User-Agent` header value.
  #[inline]
  pub fn user_agent(&self) -> &str {
    self.user_agent.as_str()
  }

  /// Returns the canonical SNIP-12 Starknet domain metadata for this network.
  #[inline]
  pub const fn starknet_domain(&self) -> StarknetDomainInfo {
    self.network.starknet_domain()
  }

  /// Returns the EIP-712 onboarding signing domain for this network.
  #[inline]
  pub const fn eip712_signing_domain(&self) -> &'static str {
    self.network.eip712_signing_domain()
  }

  /// Returns a cloned [`Utf8Bytes`] copy of the configured `User-Agent` header value.
  #[inline]
  pub fn user_agent_bytes(&self) -> Utf8Bytes {
    self.user_agent.clone()
  }

  /// Builds a full REST URL by joining `rest_base_url` with `path_and_query`.
  #[inline]
  pub fn join_rest_url(&self, path_and_query: &str) -> String {
    let joined = self.rest.join_path_and_query(path_and_query);
    String::from(joined.as_str())
  }

  /// Builds the full WebSocket v1 URL for `stream` (`/stream.extended.exchange/v1/...`).
  #[inline]
  pub fn ws_v1_url(&self, stream: &WsV1Stream) -> String {
    let joined = self
      .ws_host
      .join_path_and_query(stream.path_and_query().as_str());
    String::from(joined.as_str())
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::official(Network::Mainnet)
  }
}

pub(crate) fn is_valid_user_agent(raw: &str) -> bool {
  let trimmed = raw.trim();
  !trimmed.is_empty() && !trimmed.bytes().any(|b| b.is_ascii_control())
}

fn normalize_user_agent(raw: &str) -> Result<Utf8Bytes, EndpointConfigError> {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return Err(EndpointConfigError::new(
      EndpointUrlField::UserAgent,
      EndpointUrlError::Empty,
    ));
  }
  if trimmed.bytes().any(|b| b.is_ascii_control()) {
    return Err(EndpointConfigError::new(
      EndpointUrlField::UserAgent,
      EndpointUrlError::InvalidCharacters,
    ));
  }
  Ok(Utf8Bytes::copy_from_str(trimmed))
}
