//! Configurable and validated endpoint URLs and mandatory `User-Agent` settings for Extended.

use std::string::String;

use vitrina::View;
use xtencurl_types::{Utf8Bytes, ws::v1::WsV1Stream};

use crate::{
  error::{EndpointConfigError, EndpointUrlField, InvalidEndpointUrlReason},
  network::{DEFAULT_USER_AGENT, Network, StarknetDomainInfo},
};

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
    let rest_base_url = match self.rest_base_url.as_deref() {
      Some(url) => normalize_http_base_url(url, EndpointUrlField::RestBaseUrl)?,
      None => String::from(self.network.rest_base_url()),
    };
    let ws_host_url = match self.ws_host_url.as_deref() {
      Some(url) => normalize_ws_base_url(url, EndpointUrlField::WsHostUrl)?,
      None => String::from(self.network.ws_host_url()),
    };
    let ws_v2_rpc_url = match self.ws_v2_rpc_url.as_deref() {
      Some(url) => normalize_ws_url(url, EndpointUrlField::WsV2RpcUrl)?,
      None => String::from(self.network.ws_v2_rpc_url()),
    };
    let user_agent = match self.user_agent.as_deref() {
      Some(ua) => normalize_user_agent(ua)?,
      None => Utf8Bytes::copy_from_str(DEFAULT_USER_AGENT),
    };

    Ok(Endpoints {
      network: self.network,
      rest_base_url,
      ws_host_url,
      ws_v2_rpc_url,
      user_agent,
    })
  }
}

/// Validated, ready-to-use Extended REST, WebSocket v1, WebSocket v2, and `User-Agent` endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(attrs(inline)))]
pub struct Endpoints {
  /// Target Extended network.
  #[view(get(const))]
  network: Network,
  /// Validated REST API base URL (no trailing slash).
  rest_base_url: String,
  /// Validated WebSocket host base URL (no trailing slash).
  ws_host_url: String,
  /// Validated WebSocket v2 JSON-RPC 2.0 URL.
  ws_v2_rpc_url: String,
  /// Validated non-empty `User-Agent` header value required by Extended's edge proxy.
  user_agent: Utf8Bytes,
}

impl Endpoints {
  /// Creates resolved endpoints for the canonical Extended URLs of `network`.
  #[inline]
  pub fn official(network: Network) -> Self {
    Self {
      network,
      rest_base_url: String::from(network.rest_base_url()),
      ws_host_url: String::from(network.ws_host_url()),
      ws_v2_rpc_url: String::from(network.ws_v2_rpc_url()),
      user_agent: Utf8Bytes::copy_from_str(DEFAULT_USER_AGENT),
    }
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
    join_base_and_path(self.rest_base_url.as_str(), path_and_query)
  }

  /// Builds the full WebSocket v1 URL for `stream` (`/stream.extended.exchange/v1/...`).
  #[inline]
  pub fn ws_v1_url(&self, stream: &WsV1Stream) -> String {
    join_base_and_path(self.ws_host_url.as_str(), stream.path_and_query().as_str())
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::official(Network::Mainnet)
  }
}

pub(crate) fn join_base_and_path(base: &str, path_and_query: &str) -> String {
  let base = base.trim_end_matches('/');
  let mut out = String::with_capacity(base.len() + path_and_query.len() + 1);
  out.push_str(base);
  if !path_and_query.starts_with('/') && !path_and_query.is_empty() {
    out.push('/');
  }
  out.push_str(path_and_query);
  out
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
      InvalidEndpointUrlReason::Empty,
    ));
  }
  if trimmed.bytes().any(|b| b.is_ascii_control()) {
    return Err(EndpointConfigError::new(
      EndpointUrlField::UserAgent,
      InvalidEndpointUrlReason::InvalidCharacters,
    ));
  }
  Ok(Utf8Bytes::copy_from_str(trimmed))
}

fn normalize_http_base_url(
  raw: &str,
  field: EndpointUrlField,
) -> Result<String, EndpointConfigError> {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::Empty,
    ));
  }
  if trimmed
    .bytes()
    .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
  {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::InvalidCharacters,
    ));
  }
  let rest = if let Some(rest) = trimmed.strip_prefix("https://") {
    rest
  } else if let Some(rest) = trimmed.strip_prefix("http://") {
    rest
  } else {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::UnsupportedScheme,
    ));
  };
  if rest.contains('?') || rest.contains('#') {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::UnexpectedQueryOrFragment,
    ));
  }
  let authority = rest.split('/').next().unwrap_or("");
  if authority.is_empty() || authority.starts_with(':') {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::MissingHost,
    ));
  }
  Ok(String::from(trimmed.trim_end_matches('/')))
}

fn normalize_ws_base_url(
  raw: &str,
  field: EndpointUrlField,
) -> Result<String, EndpointConfigError> {
  let normalized = normalize_ws_url(raw, field)?;
  if normalized.contains('?') {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::UnexpectedQueryOrFragment,
    ));
  }
  Ok(String::from(normalized.trim_end_matches('/')))
}

fn normalize_ws_url(raw: &str, field: EndpointUrlField) -> Result<String, EndpointConfigError> {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::Empty,
    ));
  }
  if trimmed
    .bytes()
    .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
  {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::InvalidCharacters,
    ));
  }
  let rest = if let Some(rest) = trimmed.strip_prefix("wss://") {
    rest
  } else if let Some(rest) = trimmed.strip_prefix("ws://") {
    rest
  } else {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::UnsupportedScheme,
    ));
  };
  if rest.contains('#') {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::UnexpectedQueryOrFragment,
    ));
  }
  let authority = rest.split(['/', '?']).next().unwrap_or("");
  if authority.is_empty() || authority.starts_with(':') {
    return Err(EndpointConfigError::new(
      field,
      InvalidEndpointUrlReason::MissingHost,
    ));
  }
  Ok(String::from(trimmed))
}
