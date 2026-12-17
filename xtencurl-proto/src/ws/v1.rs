//! Transport-blind state machine for Extended WebSocket v1 URL-routed streams
//! (`/stream.extended.exchange/v1/...`).
//!
//! Each WebSocket v1 connection binds to one `WsV1Stream`. Sequence numbers (`seq`) are
//! strictly monotonic starting at **`1`**; any gap requires reconnecting and resynchronizing.

use std::boxed::Box;
#[cfg(feature = "serde")]
use std::vec::Vec;

#[cfg(feature = "serde")]
use serde::de::DeserializeOwned;
use vitrina::View;
use xtencurl_types::{
  Utf8Bytes,
  ws::v1::{WsV1AccountMessage, WsV1Envelope, WsV1Stream},
};

use crate::{
  auth::ApiKey,
  endpoints::Endpoints,
  error::EncodeError,
  ws::limits::{WsHandshakeRequest, WsSessionConfig},
};
#[cfg(feature = "serde")]
use crate::{
  error::DecodeError,
  http::codec::{DefaultJsonCodec, JsonCodec},
};

/// Connection lifecycle state of a [`WsV1Session`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum WsV1State {
  /// Transport is disconnected or awaiting HTTP Upgrade completion.
  #[default]
  Disconnected,
  /// Transport is connected and receiving stream frames.
  Connected,
}

/// Sequence discontinuity detected on an Extended WebSocket v1 or v2 connection.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsSequenceGap {
  /// Next expected monotonic sequence number.
  expected: u64,
  /// Sequence number actually received on the wire.
  actual: u64,
}

/// Events produced by [`WsV1Session::on_text_frame`] for generic public v1 streams.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsV1Event<T> {
  /// Decoded typed stream envelope.
  Message(WsV1Envelope<T>),
  /// Sequence number discontinuity detected (`actual != expected`); caller should reconnect.
  SequenceGap(WsSequenceGap),
  /// Server-reported error string inside the envelope (`error` field).
  ServerError(Utf8Bytes),
  /// Inbound silence exceeded `silence_timeout_ms`; caller should reconnect.
  SilenceTimeout,
}

/// Events produced by [`WsV1Session::on_account_frame`] for the private `/account` v1 stream.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsV1AccountEvent {
  /// Decoded discriminated private account frame (`ORDER`, `TRADE`, `BALANCE`, `POSITION`,
  /// `SPOT_BALANCE`, `DEPOSIT`, `WITHDRAWAL`).
  Message(Box<WsV1AccountMessage>),
  /// Sequence number discontinuity detected (`actual != expected`); caller should reconnect.
  SequenceGap(WsSequenceGap),
  /// Inbound silence exceeded `silence_timeout_ms`; caller should reconnect.
  SilenceTimeout,
}

/// Deterministic, transport-blind session driver for a single Extended WebSocket v1 stream.
///
/// Tracks:
/// - URL and mandatory HTTP Upgrade headers (`User-Agent` + optional `X-Api-Key`),
/// - monotonic sequence validation starting at **`1`**, and
/// - RFC 6455 Ping/frame silence deadlines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsV1Session {
  stream: WsV1Stream,
  config: WsSessionConfig,
  state: WsV1State,
  expected_seq: u64,
  last_rx_ms: Option<u64>,
  last_ping_rx_ms: Option<u64>,
  silence_signaled: bool,
}

impl WsV1Session {
  /// Creates a new disconnected WebSocket v1 session for `stream` and `config`.
  #[inline]
  pub const fn new(stream: WsV1Stream, config: WsSessionConfig) -> Self {
    Self {
      stream,
      config,
      state: WsV1State::Disconnected,
      expected_seq: 1,
      last_rx_ms: None,
      last_ping_rx_ms: None,
      silence_signaled: false,
    }
  }

  /// Creates a new disconnected WebSocket v1 session with [`WsSessionConfig::default`].
  #[inline]
  pub fn with_defaults(stream: WsV1Stream) -> Self {
    Self::new(stream, WsSessionConfig::default())
  }

  /// Returns the target [`WsV1Stream`] bound to this session.
  #[inline]
  pub const fn stream(&self) -> &WsV1Stream {
    &self.stream
  }

  /// Returns the session keepalive and silence configuration.
  #[inline]
  pub const fn config(&self) -> WsSessionConfig {
    self.config
  }

  /// Returns the current connection lifecycle state.
  #[inline]
  pub const fn state(&self) -> WsV1State {
    self.state
  }

  /// Returns the next expected sequence number (starts at `1` on every new connection).
  #[inline]
  pub const fn expected_seq(&self) -> u64 {
    self.expected_seq
  }

  /// Returns the timestamp of the last received server RFC 6455 Ping, if any.
  #[inline]
  pub const fn last_ping_rx_ms(&self) -> Option<u64> {
    self.last_ping_rx_ms
  }

  /// Builds the HTTP Upgrade [`WsHandshakeRequest`] for `endpoints` and optional `api_key`.
  ///
  /// Returns [`EncodeError::MissingApiKey`] if `stream.requires_auth()` is `true` (`/account`) and
  /// `api_key` is `None`.
  pub fn handshake_request(
    &self,
    endpoints: &Endpoints,
    api_key: Option<&ApiKey>,
  ) -> Result<WsHandshakeRequest, EncodeError> {
    let key = if self.stream.requires_auth() {
      let k = api_key.ok_or(EncodeError::MissingApiKey)?;
      Some(k.to_utf8_bytes())
    } else {
      None
    };
    Ok(WsHandshakeRequest::new(
      endpoints.ws_v1_url(&self.stream),
      endpoints.user_agent_bytes(),
      key,
    ))
  }

  /// Transitions the session to [`WsV1State::Connected`] at `now_ms`, resetting `expected_seq` to `1`.
  #[inline]
  pub fn on_connected(&mut self, now_ms: u64) {
    self.state = WsV1State::Connected;
    self.expected_seq = 1;
    self.last_rx_ms = Some(now_ms);
    self.last_ping_rx_ms = None;
    self.silence_signaled = false;
  }

  /// Transitions the session to [`WsV1State::Disconnected`] and resets sequence tracking.
  #[inline]
  pub fn on_disconnected(&mut self) {
    self.state = WsV1State::Disconnected;
    self.expected_seq = 1;
    self.last_rx_ms = None;
    self.last_ping_rx_ms = None;
    self.silence_signaled = false;
  }

  /// Records receipt of a WebSocket RFC 6455 Ping frame from Extended (every ~15 s), refreshing
  /// liveness deadlines. Callers must still send an RFC 6455 Pong within 10 s at the transport layer.
  #[inline]
  pub fn on_server_ping(&mut self, now_ms: u64) {
    if self.state.is_connected() {
      self.last_rx_ms = Some(now_ms);
      self.last_ping_rx_ms = Some(now_ms);
      self.silence_signaled = false;
    }
  }

  /// Records an incoming envelope's sequence number and returns a [`WsSequenceGap`] if `actual`
  /// diverged from `expected_seq`.
  #[inline]
  pub fn check_seq(&mut self, now_ms: u64, actual: u64) -> Option<WsSequenceGap> {
    self.last_rx_ms = Some(now_ms);
    self.silence_signaled = false;
    let expected = self.expected_seq;
    self.expected_seq = actual.saturating_add(1);
    if actual != expected {
      Some(WsSequenceGap::new(expected, actual))
    } else {
      None
    }
  }

  /// Decodes an inbound text frame for a typed public v1 stream using [`DefaultJsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[inline]
  pub fn on_text_frame<T: DeserializeOwned>(
    &mut self,
    now_ms: u64,
    text: &str,
  ) -> Result<Vec<WsV1Event<T>>, DecodeError> {
    self.on_text_frame_with(&DefaultJsonCodec::default(), now_ms, text)
  }

  /// Decodes an inbound text frame for a typed public v1 stream using a custom [`JsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  pub fn on_text_frame_with<C: JsonCodec, T: DeserializeOwned>(
    &mut self,
    codec: &C,
    now_ms: u64,
    text: &str,
  ) -> Result<Vec<WsV1Event<T>>, DecodeError> {
    let envelope: WsV1Envelope<T> = codec.decode_slice(text.as_bytes())?;
    let mut events = Vec::new();
    if let Some(gap) = self.check_seq(now_ms, envelope.seq()) {
      events.push(WsV1Event::SequenceGap(gap));
    }
    if let Some(err) = envelope.error() {
      events.push(WsV1Event::ServerError(Utf8Bytes::copy_from_str(err)));
    }
    events.push(WsV1Event::Message(envelope));
    Ok(events)
  }

  /// Decodes an inbound text frame on the private `/account` v1 stream using [`DefaultJsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[inline]
  pub fn on_account_frame(
    &mut self,
    now_ms: u64,
    text: &str,
  ) -> Result<Vec<WsV1AccountEvent>, DecodeError> {
    self.on_account_frame_with(&DefaultJsonCodec::default(), now_ms, text)
  }

  /// Decodes an inbound text frame on the private `/account` v1 stream using a custom [`JsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  pub fn on_account_frame_with<C: JsonCodec>(
    &mut self,
    codec: &C,
    now_ms: u64,
    text: &str,
  ) -> Result<Vec<WsV1AccountEvent>, DecodeError> {
    let message: WsV1AccountMessage = codec.decode_slice(text.as_bytes())?;
    let mut events = Vec::new();
    if let Some(gap) = self.check_seq(now_ms, message.seq()) {
      events.push(WsV1AccountEvent::SequenceGap(gap));
    }
    events.push(WsV1AccountEvent::Message(Box::new(message)));
    Ok(events)
  }

  /// Returns the next silence deadline timestamp in milliseconds, if the session is connected and
  /// silence detection is enabled.
  #[inline]
  pub fn poll_timeout(&self) -> Option<u64> {
    if !self.state.is_connected() || self.silence_signaled || self.config.silence_timeout_ms() == 0
    {
      return None;
    }
    self
      .last_rx_ms
      .map(|rx| rx.saturating_add(self.config.silence_timeout_ms()))
  }

  /// Evaluates timeout deadlines at `now_ms`.
  ///
  /// Returns `true` once when inbound silence exceeds `silence_timeout_ms`, signaling the caller
  /// to reconnect the transport.
  #[inline]
  pub fn handle_timeout(&mut self, now_ms: u64) -> bool {
    if let Some(deadline) = self.poll_timeout()
      && now_ms >= deadline
    {
      self.silence_signaled = true;
      return true;
    }
    false
  }
}
