//! Synchronous and asynchronous WebSocket v1 (URL-routed) and v2 (multiplexed JSON-RPC 2.0)
//! clients for Extended built on [`tidecurl_transport`] and [`xtencurl_proto::ws`].

use core::time::Duration;
use std::{collections::VecDeque, time::Instant};

use serde::de::DeserializeOwned;
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, ResolvedWsConnectOptions, SyncWsConnector, SyncWsTransport,
  WsConnectOptions, WsFrame, WsOptionsError,
};
#[cfg(feature = "tokio-tungstenite")]
use tidecurl_transport::{TokioTungsteniteConnector, TokioTungsteniteTransport};
#[cfg(feature = "tungstenite")]
use tidecurl_transport::{TungsteniteConnector, TungsteniteTransport};
use vitrina::View;
use xtencurl_proto::{
  ApiKey, DecodeError, EncodeError, EndpointConfigError, EndpointOptions, Endpoints, Network,
  USER_AGENT_HEADER, X_API_KEY_HEADER,
  ws::{
    WsHandshakeRequest, WsSessionConfig, WsV1AccountEvent, WsV1Event, WsV1Session, WsV2Event,
    WsV2RpcSession, encode_ws_v2_request,
  },
};
use xtencurl_types::{
  Utf8Bytes,
  ws::{
    v1::WsV1Stream,
    v2::{WsV2RpcId, WsV2SubscribeParams},
  },
};

/// Error returned by Extended WebSocket v1 and v2 clients.
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientError<E> {
  /// Extended endpoint configuration validation failed.
  #[error("invalid Extended endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// WebSocket connection option validation failed.
  #[error("invalid WebSocket connection options: {0}")]
  Options(#[from] WsOptionsError),

  /// Encoding an Extended WebSocket request or handshake failed.
  #[error("failed to encode Extended WebSocket message: {0}")]
  Encode(#[from] EncodeError),

  /// The backing WebSocket transport failed.
  #[error("WebSocket transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding an inbound Extended WebSocket frame failed.
  #[error("failed to decode Extended WebSocket message: {0}")]
  Decode(#[from] DecodeError),

  /// The WebSocket stream closed cleanly or reached EOF.
  #[error("WebSocket connection closed")]
  Closed,
}

/// Configuration bundle shared by Extended WebSocket v1 and v2 clients.
///
/// `ApiKey` redacts itself in `Debug` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsClientOptions {
  endpoints: EndpointOptions,
  connect: WsConnectOptions,
  session: WsSessionConfig,
  api_key: Option<ApiKey>,
}

impl Default for WsClientOptions {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}

impl WsClientOptions {
  /// Creates WebSocket client options targeting Extended Mainnet.
  #[inline]
  pub fn mainnet() -> Self {
    Self::official(Network::Mainnet)
  }

  /// Creates WebSocket client options targeting Extended Testnet.
  #[inline]
  pub fn testnet() -> Self {
    Self::official(Network::Testnet)
  }

  /// Creates WebSocket client options targeting `network`.
  #[inline]
  pub fn official(network: Network) -> Self {
    Self {
      endpoints: EndpointOptions::official(network),
      connect: WsConnectOptions::new(network.ws_v2_rpc_url()),
      session: WsSessionConfig::default(),
      api_key: None,
    }
  }

  /// Replaces the Extended endpoint options (including custom `User-Agent`).
  #[must_use]
  #[inline]
  pub fn with_endpoints(mut self, endpoints: EndpointOptions) -> Self {
    self.endpoints = endpoints;
    self
  }

  /// Replaces the underlying [`WsConnectOptions`] (timeouts, extra headers, reconnect policy).
  ///
  /// The URL, mandatory `User-Agent`, and optional `X-Api-Key` headers are populated from the
  /// resolved [`WsHandshakeRequest`] during connection setup.
  #[must_use]
  #[inline]
  pub fn with_connect_options(mut self, connect: WsConnectOptions) -> Self {
    self.connect = connect;
    self
  }

  /// Replaces the Sans-I/O [`WsSessionConfig`].
  #[must_use]
  #[inline]
  pub const fn with_session_config(mut self, session: WsSessionConfig) -> Self {
    self.session = session;
    self
  }

  /// Attaches an `X-Api-Key` credential for authenticated WS v1 `/account` streams.
  #[must_use]
  #[inline]
  pub fn with_api_key(mut self, api_key: ApiKey) -> Self {
    self.api_key = Some(api_key);
    self
  }

  /// Returns the endpoint options.
  #[inline]
  pub const fn endpoints(&self) -> &EndpointOptions {
    &self.endpoints
  }

  /// Returns the base transport connection options.
  #[inline]
  pub const fn connect_options(&self) -> &WsConnectOptions {
    &self.connect
  }

  /// Returns the Sans-I/O session configuration.
  #[inline]
  pub const fn session_config(&self) -> WsSessionConfig {
    self.session
  }

  /// Returns the configured [`ApiKey`], if any.
  #[inline]
  pub const fn api_key(&self) -> Option<&ApiKey> {
    self.api_key.as_ref()
  }
}

/// Builds validated [`ResolvedWsConnectOptions`] from a protocol [`WsHandshakeRequest`] and base
/// transport [`WsConnectOptions`].
pub fn build_connect_options(
  handshake: &WsHandshakeRequest,
  base: &WsConnectOptions,
) -> Result<ResolvedWsConnectOptions, WsOptionsError> {
  let mut opts = base
    .clone()
    .with_url(handshake.url())
    .try_with_header(USER_AGENT_HEADER, handshake.user_agent())?;
  if let Some(key) = handshake.api_key() {
    opts = opts.try_with_sensitive_header(X_API_KEY_HEADER, key)?;
  }
  opts.resolve()
}

fn elapsed_ms(started_at: Instant) -> u64 {
  u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn text_from_bytes(bytes: Vec<u8>) -> Result<String, DecodeError> {
  String::from_utf8(bytes).map_err(|_| DecodeError::UnexpectedResponse("non-UTF-8 WebSocket frame"))
}

// ── WebSocket v2 Multiplexed JSON-RPC 2.0 Clients ────────────────────────────

/// Synchronous Extended WebSocket v2 RPC client driving [`WsV2RpcSession`] over any
/// [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsV2Client<T> {
  endpoints: Endpoints,
  session: WsV2RpcSession,
  transport: T,
  events: VecDeque<WsV2Event>,
  started_at: Instant,
}

impl<T> SyncWsV2Client<T> {
  /// Returns the resolved Extended [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsV2RpcSession`].
  #[inline]
  pub const fn session(&self) -> &WsV2RpcSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsV2RpcSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsV2RpcSession {
    &mut self.session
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

  /// Returns the duration until the next keepalive or silence deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    let deadline_ms = self.session.poll_timeout()?;
    let now_ms = elapsed_ms(self.started_at);
    Some(Duration::from_millis(deadline_ms.saturating_sub(now_ms)))
  }
}

impl<T: SyncWsTransport> SyncWsV2Client<T> {
  /// Connects synchronously to Extended WS v2 `/v2/rpc` using `connector` and `options`.
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let started_at = Instant::now();
    let mut session = WsV2RpcSession::new(options.session, 0);
    let handshake = session.handshake_request(&endpoints);
    let resolved = build_connect_options(&handshake, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    session.on_connected(0);
    let mut client = Self {
      endpoints,
      session,
      transport,
      events: VecDeque::new(),
      started_at,
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Encodes and flushes all ready outbound JSON-RPC 2.0 requests from [`WsV2RpcSession`].
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(req) = self.session.poll_outbound(elapsed_ms(self.started_at)) {
      let wire = encode_ws_v2_request(&req)?;
      self
        .transport
        .send_frame(WsFrame::Text(wire))
        .map_err(WsClientError::Transport)?;
      sent += 1;
    }
    Ok(sent)
  }

  /// Registers a desired topic subscription and flushes its JSON-RPC `subscribe` request.
  pub fn subscribe(
    &mut self,
    params: WsV2SubscribeParams,
  ) -> Result<Utf8Bytes, WsClientError<T::Error>> {
    let topic = self.session.subscribe(params)?;
    self.flush_outbound()?;
    Ok(topic)
  }

  /// Removes a topic subscription by canonical `topic_id` and flushes its `unsubscribe` request.
  pub fn unsubscribe(&mut self, topic_id: &str) -> Result<bool, WsClientError<T::Error>> {
    let removed = self.session.unsubscribe(topic_id);
    self.flush_outbound()?;
    Ok(removed)
  }

  /// Sends a `list-subscriptions` JSON-RPC inspection request.
  pub fn request_list_subscriptions(
    &mut self,
  ) -> Result<Option<WsV2RpcId>, WsClientError<T::Error>> {
    let id = self.session.request_list_subscriptions();
    self.flush_outbound()?;
    Ok(id)
  }

  /// Sends an application-level `ping` JSON-RPC request.
  pub fn request_ping(&mut self) -> Result<Option<WsV2RpcId>, WsClientError<T::Error>> {
    let id = self.session.request_ping(elapsed_ms(self.started_at));
    self.flush_outbound()?;
    Ok(id)
  }

  /// Advances keepalive/silence timers, flushes outbound requests, and waits up to `read_timeout`
  /// for the next [`WsV2Event`].
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsV2Event>, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.events.pop_front() {
        return Ok(Some(ev));
      }
      let timeout_events = self.session.handle_timeout(elapsed_ms(self.started_at));
      self.events.extend(timeout_events);
      self.flush_outbound()?;
      if let Some(ev) = self.events.pop_front() {
        return Ok(Some(ev));
      }

      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };

      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let produced = self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text)?;
          self.events.extend(produced);
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let produced = self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text)?;
          self.events.extend(produced);
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_server_ping(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .map_err(WsClientError::Transport)?;
        }
        Some(WsFrame::Pong(_)) => {}
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          let produced = self.session.handle_timeout(elapsed_ms(self.started_at));
          self.events.extend(produced);
          self.flush_outbound()?;
          return Ok(self.events.pop_front());
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous Extended WebSocket v2 RPC client driving [`WsV2RpcSession`] over any
/// [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsV2Client<T> {
  endpoints: Endpoints,
  session: WsV2RpcSession,
  transport: T,
  events: VecDeque<WsV2Event>,
  started_at: Instant,
}

impl<T> AsyncWsV2Client<T> {
  /// Returns the resolved Extended [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsV2RpcSession`].
  #[inline]
  pub const fn session(&self) -> &WsV2RpcSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsV2RpcSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsV2RpcSession {
    &mut self.session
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

  /// Returns the duration until the next keepalive or silence deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    let deadline_ms = self.session.poll_timeout()?;
    let now_ms = elapsed_ms(self.started_at);
    Some(Duration::from_millis(deadline_ms.saturating_sub(now_ms)))
  }
}

impl<T: AsyncWsTransport> AsyncWsV2Client<T> {
  /// Connects asynchronously to Extended WS v2 `/v2/rpc` using `connector` and `options`.
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let started_at = Instant::now();
    let mut session = WsV2RpcSession::new(options.session, 0);
    let handshake = session.handshake_request(&endpoints);
    let resolved = build_connect_options(&handshake, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    session.on_connected(0);
    let mut client = Self {
      endpoints,
      session,
      transport,
      events: VecDeque::new(),
      started_at,
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Encodes and flushes all ready outbound JSON-RPC 2.0 requests asynchronously.
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(req) = self.session.poll_outbound(elapsed_ms(self.started_at)) {
      let wire = encode_ws_v2_request(&req)?;
      self
        .transport
        .send_frame(WsFrame::Text(wire))
        .await
        .map_err(WsClientError::Transport)?;
      sent += 1;
    }
    Ok(sent)
  }

  /// Advances keepalive and silence timers asynchronously, flushing any scheduled `ping` RPC and
  /// returning the next triggered timeout event, if any.
  pub async fn tick_timeout(&mut self) -> Result<Option<WsV2Event>, WsClientError<T::Error>> {
    let produced = self.session.handle_timeout(elapsed_ms(self.started_at));
    self.events.extend(produced);
    self.flush_outbound().await?;
    Ok(self.events.pop_front())
  }

  /// Registers a desired topic subscription and flushes its JSON-RPC `subscribe` request.
  pub async fn subscribe(
    &mut self,
    params: WsV2SubscribeParams,
  ) -> Result<Utf8Bytes, WsClientError<T::Error>> {
    let topic = self.session.subscribe(params)?;
    self.flush_outbound().await?;
    Ok(topic)
  }

  /// Removes a topic subscription by canonical `topic_id` and flushes its `unsubscribe` request.
  pub async fn unsubscribe(&mut self, topic_id: &str) -> Result<bool, WsClientError<T::Error>> {
    let removed = self.session.unsubscribe(topic_id);
    self.flush_outbound().await?;
    Ok(removed)
  }

  /// Sends a `list-subscriptions` JSON-RPC inspection request asynchronously.
  pub async fn request_list_subscriptions(
    &mut self,
  ) -> Result<Option<WsV2RpcId>, WsClientError<T::Error>> {
    let id = self.session.request_list_subscriptions();
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Sends an application-level `ping` JSON-RPC request asynchronously.
  pub async fn request_ping(&mut self) -> Result<Option<WsV2RpcId>, WsClientError<T::Error>> {
    let id = self.session.request_ping(elapsed_ms(self.started_at));
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Awaits the next [`WsV2Event`], automatically replying to RFC 6455 Ping frames.
  pub async fn next_event(&mut self) -> Result<WsV2Event, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.events.pop_front() {
        return Ok(ev);
      }
      if let Some(ev) = self.tick_timeout().await? {
        return Ok(ev);
      }
      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let produced = self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text)?;
          self.events.extend(produced);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let produced = self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text)?;
          self.events.extend(produced);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_server_ping(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .await
            .map_err(WsClientError::Transport)?;
        }
        Some(WsFrame::Pong(_)) => {}
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

// ── WebSocket v1 URL-Routed Stream Clients ───────────────────────────────────

/// Synchronous Extended WebSocket v1 URL-routed stream client driving [`WsV1Session`] over any
/// [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsV1Client<T> {
  endpoints: Endpoints,
  session: WsV1Session,
  transport: T,
  started_at: Instant,
}

impl<T> SyncWsV1Client<T> {
  /// Returns the resolved Extended [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsV1Session`].
  #[inline]
  pub const fn session(&self) -> &WsV1Session {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsV1Session`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsV1Session {
    &mut self.session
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

  /// Returns the duration until the next inbound silence deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    let deadline_ms = self.session.poll_timeout()?;
    let now_ms = elapsed_ms(self.started_at);
    Some(Duration::from_millis(deadline_ms.saturating_sub(now_ms)))
  }
}

impl<T: SyncWsTransport> SyncWsV1Client<T> {
  /// Connects synchronously to an Extended WS v1 `stream` using `connector` and `options`.
  pub fn connect<C>(
    connector: &C,
    stream: WsV1Stream,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let mut session = WsV1Session::new(stream, options.session);
    let handshake = session.handshake_request(&endpoints, options.api_key.as_ref())?;
    let resolved = build_connect_options(&handshake, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    session.on_connected(0);
    Ok(Self {
      endpoints,
      session,
      transport,
      started_at,
    })
  }

  /// Reads the next typed public v1 frame batch, returning `Ok(None)` when `read_timeout` elapses
  /// without a frame or silence timeout.
  pub fn next_events<M: DeserializeOwned>(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<Vec<WsV1Event<M>>>, WsClientError<T::Error>> {
    loop {
      if self.session.handle_timeout(elapsed_ms(self.started_at)) {
        return Ok(Some(vec![WsV1Event::SilenceTimeout]));
      }
      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };
      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          return Ok(Some(
            self
              .session
              .on_text_frame(elapsed_ms(self.started_at), &text)?,
          ));
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          return Ok(Some(
            self
              .session
              .on_text_frame(elapsed_ms(self.started_at), &text)?,
          ));
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_server_ping(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .map_err(WsClientError::Transport)?;
        }
        Some(WsFrame::Pong(_)) => {}
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          if self.session.handle_timeout(elapsed_ms(self.started_at)) {
            return Ok(Some(vec![WsV1Event::SilenceTimeout]));
          }
          return Ok(None);
        }
      }
    }
  }

  /// Reads the next private `/account` v1 frame batch.
  pub fn next_account_events(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<Vec<WsV1AccountEvent>>, WsClientError<T::Error>> {
    loop {
      if self.session.handle_timeout(elapsed_ms(self.started_at)) {
        return Ok(Some(vec![WsV1AccountEvent::SilenceTimeout]));
      }
      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };
      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          return Ok(Some(
            self
              .session
              .on_account_frame(elapsed_ms(self.started_at), &text)?,
          ));
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          return Ok(Some(
            self
              .session
              .on_account_frame(elapsed_ms(self.started_at), &text)?,
          ));
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_server_ping(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .map_err(WsClientError::Transport)?;
        }
        Some(WsFrame::Pong(_)) => {}
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          if self.session.handle_timeout(elapsed_ms(self.started_at)) {
            return Ok(Some(vec![WsV1AccountEvent::SilenceTimeout]));
          }
          return Ok(None);
        }
      }
    }
  }

  /// Marks the session disconnected and sends a clean WebSocket close frame.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous Extended WebSocket v1 URL-routed stream client driving [`WsV1Session`] over any
/// [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsV1Client<T> {
  endpoints: Endpoints,
  session: WsV1Session,
  transport: T,
  started_at: Instant,
}

impl<T> AsyncWsV1Client<T> {
  /// Returns the resolved Extended [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsV1Session`].
  #[inline]
  pub const fn session(&self) -> &WsV1Session {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsV1Session`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsV1Session {
    &mut self.session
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

  /// Returns the duration until the next inbound silence deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    let deadline_ms = self.session.poll_timeout()?;
    let now_ms = elapsed_ms(self.started_at);
    Some(Duration::from_millis(deadline_ms.saturating_sub(now_ms)))
  }
}

impl<T: AsyncWsTransport> AsyncWsV1Client<T> {
  /// Connects asynchronously to an Extended WS v1 `stream` using `connector` and `options`.
  pub async fn connect<C>(
    connector: &C,
    stream: WsV1Stream,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let mut session = WsV1Session::new(stream, options.session);
    let handshake = session.handshake_request(&endpoints, options.api_key.as_ref())?;
    let resolved = build_connect_options(&handshake, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    session.on_connected(0);
    Ok(Self {
      endpoints,
      session,
      transport,
      started_at,
    })
  }

  /// Evaluates inbound silence timeout against the monotonic clock.
  #[inline]
  pub fn check_silence_timeout(&mut self) -> bool {
    self.session.handle_timeout(elapsed_ms(self.started_at))
  }

  /// Awaits the next typed public v1 frame batch, automatically replying to RFC 6455 Ping frames.
  pub async fn next_events<M: DeserializeOwned>(
    &mut self,
  ) -> Result<Vec<WsV1Event<M>>, WsClientError<T::Error>> {
    loop {
      if self.check_silence_timeout() {
        return Ok(vec![WsV1Event::SilenceTimeout]);
      }
      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          return Ok(
            self
              .session
              .on_text_frame(elapsed_ms(self.started_at), &text)?,
          );
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          return Ok(
            self
              .session
              .on_text_frame(elapsed_ms(self.started_at), &text)?,
          );
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_server_ping(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .await
            .map_err(WsClientError::Transport)?;
        }
        Some(WsFrame::Pong(_)) => {}
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Awaits the next private `/account` v1 frame batch, automatically replying to RFC 6455 Ping
  /// frames.
  pub async fn next_account_events(
    &mut self,
  ) -> Result<Vec<WsV1AccountEvent>, WsClientError<T::Error>> {
    loop {
      if self.check_silence_timeout() {
        return Ok(vec![WsV1AccountEvent::SilenceTimeout]);
      }
      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          return Ok(
            self
              .session
              .on_account_frame(elapsed_ms(self.started_at), &text)?,
          );
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          return Ok(
            self
              .session
              .on_account_frame(elapsed_ms(self.started_at), &text)?,
          );
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_server_ping(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .await
            .map_err(WsClientError::Transport)?;
        }
        Some(WsFrame::Pong(_)) => {}
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

// ── Concrete Tungstenite & Tokio-Tungstenite Aliases ─────────────────────────

/// Blocking Extended WS v2 client backed by [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsV2Client = SyncWsV2Client<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsV2Client {
  /// Connects synchronously to Extended WS v2 `/v2/rpc` using `tungstenite` and the shared default
  /// `rustls` configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous Extended WS v2 client backed by [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsV2Client = AsyncWsV2Client<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsV2Client {
  /// Connects asynchronously to Extended WS v2 `/v2/rpc` using `tokio-tungstenite` and the shared
  /// default `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}

/// Blocking Extended WS v1 client backed by [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsV1Client = SyncWsV1Client<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsV1Client {
  /// Connects synchronously to an Extended WS v1 `stream` using `tungstenite` and the shared
  /// default `rustls` configuration.
  pub fn connect_default(
    stream: WsV1Stream,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, stream, options)
  }
}

/// Asynchronous Extended WS v1 client backed by [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsV1Client = AsyncWsV1Client<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsV1Client {
  /// Connects asynchronously to an Extended WS v1 `stream` using `tokio-tungstenite` and the
  /// shared default `rustls` configuration.
  pub async fn connect_default(
    stream: WsV1Stream,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, stream, options).await
  }
}
