//! WebSocket handshake parameters, keepalive intervals, and outbound pacing limits for Extended.

use core::fmt;
use std::string::String;

use vitrina::View;
use xtencurl_types::Utf8Bytes;

/// Server RFC 6455 Ping cadence on Extended WebSocket v1 and v2 connections (`15,000` ms).
pub const SERVER_PING_INTERVAL_MS: u64 = 15_000;

/// Server Pong response deadline before Extended closes the connection (`10,000` ms).
pub const SERVER_PONG_TIMEOUT_MS: u64 = 10_000;

/// Default client application-level `ping` RPC cadence on WS v2 (`15,000` ms).
pub const DEFAULT_CLIENT_PING_INTERVAL_MS: u64 = 15_000;

/// Default timeout awaiting a WS v2 `ping` RPC ACK (`10,000` ms).
pub const DEFAULT_CLIENT_PING_TIMEOUT_MS: u64 = 10_000;

/// Default connection silence timeout before signaling reconnect (`35,000` ms).
pub const DEFAULT_SILENCE_TIMEOUT_MS: u64 = 35_000;

/// Default maximum outbound JSON-RPC messages per minute on a WS v2 connection.
pub const DEFAULT_OUTBOUND_MAX_PER_MIN: u32 = 120;

/// Default maximum concurrent topic subscriptions tracked per WS v2 session.
pub const DEFAULT_MAX_SUBSCRIPTIONS: usize = 256;

/// Keepalive, silence-detection, and outbound pacing configuration for Extended WebSocket sessions.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(const, attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSessionConfig {
  /// Interval in milliseconds between client JSON-RPC `ping` heartbeats on WS v2 (`0` disables).
  client_ping_interval_ms: u64,
  /// Maximum time in milliseconds to wait for a client `ping` RPC response before timing out.
  client_ping_timeout_ms: u64,
  /// Maximum inbound silence duration in milliseconds before signaling reconnect (`0` disables).
  silence_timeout_ms: u64,
  /// Maximum outbound JSON-RPC messages permitted per rolling minute on WS v2.
  outbound_max_per_min: u32,
  /// Maximum concurrent topic subscriptions tracked by a WS v2 session.
  max_subscriptions: usize,
}

impl Default for WsSessionConfig {
  #[inline]
  fn default() -> Self {
    Self {
      client_ping_interval_ms: DEFAULT_CLIENT_PING_INTERVAL_MS,
      client_ping_timeout_ms: DEFAULT_CLIENT_PING_TIMEOUT_MS,
      silence_timeout_ms: DEFAULT_SILENCE_TIMEOUT_MS,
      outbound_max_per_min: DEFAULT_OUTBOUND_MAX_PER_MIN,
      max_subscriptions: DEFAULT_MAX_SUBSCRIPTIONS,
    }
  }
}

/// Wire-ready HTTP Upgrade handshake parameters for an Extended WebSocket v1 or v2 connection.
///
/// Always carries the mandatory `User-Agent` header required by Extended's edge proxy and
/// optionally carries `X-Api-Key` (redacted in `Debug` output) for authenticated v1 `/account`
/// streams.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct WsHandshakeRequest {
  url: String,
  user_agent: Utf8Bytes,
  api_key: Option<Utf8Bytes>,
}

impl WsHandshakeRequest {
  /// Creates a handshake descriptor with `url`, mandatory `user_agent`, and optional `api_key`.
  #[inline]
  pub fn new(url: String, user_agent: Utf8Bytes, api_key: Option<Utf8Bytes>) -> Self {
    Self {
      url,
      user_agent,
      api_key,
    }
  }

  /// Returns the target `ws://` or `wss://` connection URL.
  #[inline]
  pub fn url(&self) -> &str {
    self.url.as_str()
  }

  /// Returns the mandatory `User-Agent` header value for the HTTP Upgrade request.
  #[inline]
  pub fn user_agent(&self) -> &str {
    self.user_agent.as_str()
  }

  /// Returns the `X-Api-Key` header value for authenticated streams, if present.
  #[inline]
  pub fn api_key(&self) -> Option<&str> {
    self.api_key.as_ref().map(Utf8Bytes::as_str)
  }
}

impl fmt::Debug for WsHandshakeRequest {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let api_key_display = self.api_key.as_ref().map(|_| "[REDACTED]");
    f.debug_struct("WsHandshakeRequest")
      .field("url", &self.url)
      .field("user_agent", &self.user_agent)
      .field("api_key", &api_key_display)
      .finish()
  }
}
