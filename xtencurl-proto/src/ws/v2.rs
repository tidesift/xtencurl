//! Transport-blind multiplexed JSON-RPC 2.0 state machine for Extended WebSocket v2
//! (`/stream.extended.exchange/v2/rpc`).
//!
//! Key live-verified Extended WS v2 protocol invariants encoded here:
//! - Clients send numeric JSON-RPC `"id": 1`; Extended responds with stringified `"id": "1"`
//!   (normalized transparently by `WsV2RpcId`).
//! - Connection-level push `seq` starts at **`0`** (unlike WS v1 which starts at `1`).
//! - Canonical topic IDs (`WsV2SubscribeParams::topic_id()`) track desired vs. confirmed
//!   subscriptions and replay automatically across reconnects.
//! - `orderbooks` selectors with `rfqOnly: true` require `depth: "full"`.

#[cfg(feature = "serde")]
use std::string::String;
use std::{
  boxed::Box,
  collections::{BTreeMap, BTreeSet, VecDeque},
  vec::Vec,
};

use tidecurl_utils::utf8_from_string;
use vitrina::View;
use xtencurl_types::{
  ErrorCode, ThinVec, TimestampMs, Utf8Bytes, WsV2EventType, WsV2Method,
  rest::info::{Candle, FundingRatePoint, PublicTrade},
  ws::{
    v1::{WsOrderBookData, WsPriceData},
    v2::{
      WsV2AccountMessage, WsV2PushEnvelope, WsV2Request, WsV2Response, WsV2RpcId,
      WsV2SubscribeParams,
    },
  },
};

use crate::{
  endpoints::Endpoints,
  error::EncodeError,
  rate_limit::{DEFAULT_WINDOW_MS, RateLimitBudget, RateLimitConfig},
  ws::{
    limits::{WsHandshakeRequest, WsSessionConfig},
    v1::WsSequenceGap,
  },
};
#[cfg(feature = "serde")]
use crate::{
  error::DecodeError,
  http::codec::{DefaultJsonCodec, JsonCodec},
};

/// Connection lifecycle state of a [`WsV2RpcSession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum WsV2State {
  /// Transport is disconnected or awaiting HTTP Upgrade completion.
  #[default]
  Disconnected,
  /// Transport is connected to `/stream.extended.exchange/v2/rpc`.
  Connected,
}

/// Detail payload for [`WsV2Event::RpcError`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct WsV2RpcFailure {
  /// Correlated JSON-RPC request identifier.
  #[view(get(const))]
  id: WsV2RpcId,
  /// Optional numeric JSON-RPC / Extended error code.
  #[view(get(const))]
  code: Option<ErrorCode>,
  /// Human-readable error message.
  #[view(new(into))]
  message: Utf8Bytes,
}

/// Detail payload for [`WsV2PushMessage::Error`] when a push envelope carries an `error` string.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct WsV2PushError {
  /// Namespaced WS v2 event type.
  event_type: WsV2EventType,
  /// Server publish timestamp in Unix milliseconds.
  #[view(get(const))]
  ts: TimestampMs,
  /// Connection-level monotonic sequence number (starting at `0`).
  #[view(get(const))]
  seq: u64,
  /// Topic subscription ID associated with the push.
  #[view(new(into))]
  subscription: Utf8Bytes,
  /// Server error text.
  #[view(new(into))]
  error: Utf8Bytes,
}

/// Raw push container for unrecognized future WS v2 event types (when `strict-serde` is off).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct WsV2UnknownPush {
  /// Unrecognized event type tag (`WsV2EventType::Other`).
  event_type: WsV2EventType,
  /// Server publish timestamp in Unix milliseconds.
  #[view(get(const))]
  ts: TimestampMs,
  /// Connection-level monotonic sequence number (starting at `0`).
  #[view(get(const))]
  seq: u64,
  /// Topic subscription ID.
  #[view(new(into))]
  subscription: Utf8Bytes,
  /// Optional server error message.
  error: Option<Utf8Bytes>,
  /// Raw unmodified UTF-8 JSON text frame.
  #[view(new(into))]
  raw: Utf8Bytes,
}

/// Typed multiplexed push message delivered on Extended WebSocket v2 `/v2/rpc`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsV2PushMessage {
  /// Full or BBO order book snapshot (`"ORDERBOOKS.SNAPSHOT"`).
  OrderbookSnapshot(Box<WsV2PushEnvelope<WsOrderBookData>>),
  /// Incremental order book delta (`"ORDERBOOKS.DELTA"`).
  OrderbookDelta(Box<WsV2PushEnvelope<WsOrderBookData>>),
  /// Public executed trades (`"TRADES"`).
  Trades(WsV2PushEnvelope<ThinVec<PublicTrade>>),
  /// Perpetual funding rate update(s) (`"FUNDING_RATES"`).
  FundingRates(WsV2PushEnvelope<ThinVec<FundingRatePoint>>),
  /// Mark price update (`"PRICES.MP"`, accepting legacy `"PRICES.MARK"`).
  MarkPrice(WsV2PushEnvelope<WsPriceData>),
  /// Index price update (`"PRICES.IP"`, accepting legacy `"PRICES.INDEX"`).
  IndexPrice(WsV2PushEnvelope<WsPriceData>),
  /// Candlestick bar update(s) (`"CANDLES"`).
  Candles(WsV2PushEnvelope<ThinVec<Candle>>),
  /// Private authenticated account update (`"ACCOUNT.*"`).
  Account(Box<WsV2AccountMessage>),
  /// Server error push frame on a subscribed topic.
  Error(WsV2PushError),
  /// Forward-compatible raw frame for unrecognized future `type` tags (disabled under `strict-serde`).
  Unknown(WsV2UnknownPush),
}

impl WsV2PushMessage {
  /// Returns the connection-level monotonic sequence number (starting at `0`).
  #[inline]
  pub const fn seq(&self) -> u64 {
    match self {
      Self::OrderbookSnapshot(env) | Self::OrderbookDelta(env) => env.seq(),
      Self::Trades(env) => env.seq(),
      Self::FundingRates(env) => env.seq(),
      Self::MarkPrice(env) | Self::IndexPrice(env) => env.seq(),
      Self::Candles(env) => env.seq(),
      Self::Account(msg) => msg.seq(),
      Self::Error(err) => err.seq(),
      Self::Unknown(raw) => raw.seq(),
    }
  }

  /// Returns the server publish timestamp in Unix milliseconds.
  #[inline]
  pub const fn ts(&self) -> TimestampMs {
    match self {
      Self::OrderbookSnapshot(env) | Self::OrderbookDelta(env) => env.ts(),
      Self::Trades(env) => env.ts(),
      Self::FundingRates(env) => env.ts(),
      Self::MarkPrice(env) | Self::IndexPrice(env) => env.ts(),
      Self::Candles(env) => env.ts(),
      Self::Account(msg) => msg.ts(),
      Self::Error(err) => err.ts(),
      Self::Unknown(raw) => raw.ts(),
    }
  }

  /// Returns the canonical topic subscription ID that produced this push.
  #[inline]
  pub fn subscription(&self) -> &str {
    match self {
      Self::OrderbookSnapshot(env) | Self::OrderbookDelta(env) => env.subscription(),
      Self::Trades(env) => env.subscription(),
      Self::FundingRates(env) => env.subscription(),
      Self::MarkPrice(env) | Self::IndexPrice(env) => env.subscription(),
      Self::Candles(env) => env.subscription(),
      Self::Account(msg) => msg.subscription(),
      Self::Error(err) => err.subscription(),
      Self::Unknown(raw) => raw.subscription(),
    }
  }
}

/// Decoded inbound frame on `/stream.extended.exchange/v2/rpc` before session correlation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsV2InboundFrame {
  /// JSON-RPC 2.0 acknowledgement or error response correlated by `id`.
  Response(WsV2Response),
  /// Multiplexed topic push frame correlated by `subscription` and ordered by `seq`.
  Push(Box<WsV2PushMessage>),
}

/// High-level events produced by [`WsV2RpcSession`] for the calling driver or application.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsV2Event {
  /// Subscription topic ID confirmed active by the server.
  Subscribed(Utf8Bytes),
  /// Subscription topic ID confirmed removed by the server.
  Unsubscribed(Utf8Bytes),
  /// Active subscription list returned in response to `list-subscriptions`.
  SubscriptionsListed(ThinVec<Utf8Bytes>),
  /// Round-trip time in milliseconds measured from an application-level `ping` RPC.
  Pong(u64),
  /// Server returned a JSON-RPC error or `status: "ERROR"` acknowledgement.
  RpcError(WsV2RpcFailure),
  /// Multiplexed topic push event.
  Push(Box<WsV2PushMessage>),
  /// Connection-level sequence discontinuity detected (`actual != expected`); caller should reconnect.
  SequenceGap(WsSequenceGap),
  /// In-flight client `ping` RPC was not answered within `client_ping_timeout_ms`.
  PingTimeout,
  /// No inbound frames arrived within `silence_timeout_ms`.
  SilenceTimeout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingRpc {
  Subscribe(Utf8Bytes),
  Unsubscribe(Utf8Bytes),
  Ping(u64),
  ListSubscriptions,
}

/// Deterministic, transport-blind JSON-RPC 2.0 session driver for Extended WebSocket v2
/// (`/stream.extended.exchange/v2/rpc`).
#[derive(Debug, Clone)]
pub struct WsV2RpcSession {
  config: WsSessionConfig,
  state: WsV2State,
  next_rpc_id: u64,
  expected_seq: u64,
  desired: BTreeMap<Utf8Bytes, WsV2SubscribeParams>,
  confirmed: BTreeSet<Utf8Bytes>,
  pending: BTreeMap<WsV2RpcId, PendingRpc>,
  outbound: VecDeque<WsV2Request>,
  outbound_budget: RateLimitBudget,
  last_rx_ms: Option<u64>,
  last_ping_sent_ms: Option<u64>,
  in_flight_ping: Option<(WsV2RpcId, u64)>,
  ping_timeout_signaled: bool,
  silence_timeout_signaled: bool,
}

impl WsV2RpcSession {
  /// Creates a new disconnected WebSocket v2 RPC session with `config` initialized at `now_ms`.
  #[inline]
  pub fn new(config: WsSessionConfig, now_ms: u64) -> Self {
    let outbound_cfg = RateLimitConfig::new(config.outbound_max_per_min(), DEFAULT_WINDOW_MS);
    Self {
      config,
      state: WsV2State::Disconnected,
      next_rpc_id: 1,
      expected_seq: 0,
      desired: BTreeMap::new(),
      confirmed: BTreeSet::new(),
      pending: BTreeMap::new(),
      outbound: VecDeque::new(),
      outbound_budget: RateLimitBudget::new(outbound_cfg, now_ms),
      last_rx_ms: None,
      last_ping_sent_ms: None,
      in_flight_ping: None,
      ping_timeout_signaled: false,
      silence_timeout_signaled: false,
    }
  }

  /// Creates a new disconnected WebSocket v2 RPC session with [`WsSessionConfig::default`].
  #[inline]
  pub fn with_defaults(now_ms: u64) -> Self {
    Self::new(WsSessionConfig::default(), now_ms)
  }

  /// Returns the session configuration.
  #[inline]
  pub const fn config(&self) -> WsSessionConfig {
    self.config
  }

  /// Returns the current connection lifecycle state.
  #[inline]
  pub const fn state(&self) -> WsV2State {
    self.state
  }

  /// Returns the next expected connection-level push sequence number (starts at `0`).
  #[inline]
  pub const fn expected_seq(&self) -> u64 {
    self.expected_seq
  }

  /// Returns the number of desired topic subscriptions tracked for replay across reconnects.
  #[inline]
  pub fn desired_subscription_count(&self) -> usize {
    self.desired.len()
  }

  /// Returns the number of subscriptions confirmed active on the current connection.
  #[inline]
  pub fn confirmed_subscription_count(&self) -> usize {
    self.confirmed.len()
  }

  /// Returns `true` if `topic_id` is confirmed active on the current connection.
  #[inline]
  pub fn is_confirmed(&self, topic_id: &str) -> bool {
    self.confirmed.contains(topic_id)
  }

  /// Returns the number of outbound JSON-RPC requests waiting to be flushed.
  #[inline]
  pub fn pending_outbound_len(&self) -> usize {
    self.outbound.len()
  }

  /// Builds the HTTP Upgrade [`WsHandshakeRequest`] for Extended WS v2 `/v2/rpc`.
  ///
  /// WS v2 authenticates private account subscriptions in-band via `params.apiKey` rather than an
  /// upgrade header, while still requiring the mandatory `User-Agent` header.
  #[inline]
  pub fn handshake_request(&self, endpoints: &Endpoints) -> WsHandshakeRequest {
    WsHandshakeRequest::new(
      std::string::String::from(endpoints.ws_v2_rpc_url()),
      endpoints.user_agent_bytes(),
      None,
    )
  }

  fn alloc_rpc_id(&mut self) -> WsV2RpcId {
    let id = self.next_rpc_id;
    self.next_rpc_id = self.next_rpc_id.saturating_add(1).max(1);
    WsV2RpcId::new(id)
  }

  /// Transitions the session to [`WsV2State::Connected`] at `now_ms`, resets `expected_seq` to
  /// **`0`**, and queues `subscribe` JSON-RPC requests for every desired subscription.
  pub fn on_connected(&mut self, now_ms: u64) {
    self.state = WsV2State::Connected;
    self.expected_seq = 0;
    self.confirmed.clear();
    self.pending.clear();
    self.outbound.clear();
    self.last_rx_ms = Some(now_ms);
    self.last_ping_sent_ms = Some(now_ms);
    self.in_flight_ping = None;
    self.ping_timeout_signaled = false;
    self.silence_timeout_signaled = false;

    let to_replay: Vec<(Utf8Bytes, WsV2SubscribeParams)> = self
      .desired
      .iter()
      .map(|(k, v)| (k.clone(), v.clone()))
      .collect();
    for (topic, params) in to_replay {
      let id = self.alloc_rpc_id();
      self.pending.insert(id, PendingRpc::Subscribe(topic));
      self.outbound.push_back(WsV2Request::subscribe(id, params));
    }
  }

  /// Transitions the session to [`WsV2State::Disconnected`], clearing volatile connection state
  /// while retaining desired subscriptions for automatic replay on reconnect.
  pub fn on_disconnected(&mut self) {
    self.state = WsV2State::Disconnected;
    self.expected_seq = 0;
    self.confirmed.clear();
    self.pending.clear();
    self.outbound.clear();
    self.last_rx_ms = None;
    self.last_ping_sent_ms = None;
    self.in_flight_ping = None;
    self.ping_timeout_signaled = false;
    self.silence_timeout_signaled = false;
  }

  /// Registers a desired topic subscription and queues a `subscribe` JSON-RPC request if connected.
  ///
  /// Returns the canonical topic ID (for example, `"orderbooks.1.BTC-USD"` or `"account.42"`).
  /// Validates `WsV2OrderbooksSelector::is_valid()` (`rfqOnly: true` requires `depth: "full"`)
  /// and `max_subscriptions`.
  pub fn subscribe(&mut self, params: WsV2SubscribeParams) -> Result<Utf8Bytes, EncodeError> {
    if let WsV2SubscribeParams::Orderbooks(ref sel) = params
      && !sel.is_valid()
    {
      return Err(EncodeError::InvalidOrderBookSelector);
    }
    let topic = utf8_from_string(params.topic_id());
    if !self.desired.contains_key(&topic) && self.desired.len() >= self.config.max_subscriptions() {
      return Err(EncodeError::InvalidParameter(
        "maximum concurrent WS v2 subscriptions exceeded",
      ));
    }

    let already_desired = self.desired.insert(topic.clone(), params.clone()).is_some();
    if self.state.is_connected() && (!already_desired || !self.confirmed.contains(&topic)) {
      let id = self.alloc_rpc_id();
      self
        .pending
        .insert(id, PendingRpc::Subscribe(topic.clone()));
      self.outbound.push_back(WsV2Request::subscribe(id, params));
    }
    Ok(topic)
  }

  /// Removes a topic subscription by canonical `topic_id` and queues an `unsubscribe` JSON-RPC
  /// request if connected.
  ///
  /// Returns `true` if the topic was previously registered as desired.
  pub fn unsubscribe(&mut self, topic_id: &str) -> bool {
    let key = Utf8Bytes::copy_from_str(topic_id);
    let removed = self.desired.remove(&key);
    let _ = self.confirmed.remove(&key);
    let existed = removed.is_some();
    if self.state.is_connected()
      && let Some(params) = removed
    {
      let id = self.alloc_rpc_id();
      self.pending.insert(id, PendingRpc::Unsubscribe(key));
      self
        .outbound
        .push_back(WsV2Request::unsubscribe(id, params));
    }
    existed
  }

  /// Queues a `list-subscriptions` JSON-RPC inspection request when connected, returning its
  /// assigned [`WsV2RpcId`] or `None` if disconnected.
  pub fn request_list_subscriptions(&mut self) -> Option<WsV2RpcId> {
    if !self.state.is_connected() {
      return None;
    }
    let id = self.alloc_rpc_id();
    self.pending.insert(id, PendingRpc::ListSubscriptions);
    self.outbound.push_back(WsV2Request::list_subscriptions(id));
    Some(id)
  }

  /// Queues an application-level `ping` JSON-RPC request at `now_ms` if connected and no ping is
  /// currently in flight, returning its assigned [`WsV2RpcId`].
  pub fn request_ping(&mut self, now_ms: u64) -> Option<WsV2RpcId> {
    if !self.state.is_connected() || self.in_flight_ping.is_some() {
      return None;
    }
    let id = self.alloc_rpc_id();
    self.last_ping_sent_ms = Some(now_ms);
    self.in_flight_ping = Some((id, now_ms));
    self.ping_timeout_signaled = false;
    self.pending.insert(id, PendingRpc::Ping(now_ms));
    self.outbound.push_back(WsV2Request::ping(id));
    Some(id)
  }

  /// Records receipt of a server RFC 6455 Ping frame, refreshing inbound silence deadlines.
  #[inline]
  pub fn on_server_ping(&mut self, now_ms: u64) {
    if self.state.is_connected() {
      self.last_rx_ms = Some(now_ms);
      self.silence_timeout_signaled = false;
    }
  }

  /// Pops the next outbound [`WsV2Request`] permitted by the outbound pacing budget at `now_ms`.
  pub fn poll_outbound(&mut self, now_ms: u64) -> Option<WsV2Request> {
    if !self.state.is_connected() || self.outbound.is_empty() {
      return None;
    }
    if self.outbound_budget.try_acquire(1, now_ms).is_ok() {
      self.outbound.pop_front()
    } else {
      None
    }
  }

  /// Processes a decoded [`WsV2Response`] JSON-RPC acknowledgement or error frame at `now_ms`.
  pub fn on_response(&mut self, now_ms: u64, response: WsV2Response) -> Vec<WsV2Event> {
    self.last_rx_ms = Some(now_ms);
    self.silence_timeout_signaled = false;

    let mut events = Vec::new();
    let id = response.id();
    let pending = self.pending.remove(&id);

    if let Some((ping_id, _)) = self.in_flight_ping
      && ping_id == id
    {
      self.in_flight_ping = None;
      self.ping_timeout_signaled = false;
    }

    if let Some(err) = response.error() {
      events.push(WsV2Event::RpcError(WsV2RpcFailure::new(
        id,
        Some(err.code()),
        Utf8Bytes::copy_from_str(err.message()),
      )));
      return events;
    }

    let Some(res) = response.result() else {
      events.push(WsV2Event::RpcError(WsV2RpcFailure::new(
        id,
        None,
        "WS v2 JSON-RPC response contained neither result nor error",
      )));
      return events;
    };

    if res.status().is_error() {
      events.push(WsV2Event::RpcError(WsV2RpcFailure::new(
        id,
        None,
        "WS v2 JSON-RPC response returned status ERROR",
      )));
      return events;
    }

    match res.method() {
      WsV2Method::Subscribe => {
        let topic = res
          .subscription()
          .map(Utf8Bytes::copy_from_str)
          .or_else(|| match pending {
            Some(PendingRpc::Subscribe(t)) => Some(t),
            _ => None,
          });
        if let Some(topic) = topic {
          if self.desired.contains_key(&topic) {
            self.confirmed.insert(topic.clone());
          }
          events.push(WsV2Event::Subscribed(topic));
        }
      }
      WsV2Method::Unsubscribe => {
        let topic = res
          .subscription()
          .map(Utf8Bytes::copy_from_str)
          .or_else(|| match pending {
            Some(PendingRpc::Unsubscribe(t)) => Some(t),
            _ => None,
          });
        if let Some(topic) = topic {
          self.confirmed.remove(&topic);
          events.push(WsV2Event::Unsubscribed(topic));
        }
      }
      WsV2Method::Ping => {
        let rtt_ms = match pending {
          Some(PendingRpc::Ping(sent_ms)) => now_ms.saturating_sub(sent_ms),
          _ => 0,
        };
        events.push(WsV2Event::Pong(rtt_ms));
      }
      WsV2Method::ListSubscriptions => {
        let subs = match res.subscriptions() {
          Some(list) => ThinVec::from_slice(list),
          None => ThinVec::empty(),
        };
        events.push(WsV2Event::SubscriptionsListed(subs));
      }
    }

    events
  }

  /// Processes a decoded [`WsV2PushMessage`] at `now_ms`, validating connection-level sequence
  /// continuity (starting at `0`).
  pub fn on_push(&mut self, now_ms: u64, push: WsV2PushMessage) -> Vec<WsV2Event> {
    self.last_rx_ms = Some(now_ms);
    self.silence_timeout_signaled = false;

    let mut events = Vec::new();
    let actual = push.seq();
    let expected = self.expected_seq;
    self.expected_seq = actual.saturating_add(1);
    if actual != expected {
      events.push(WsV2Event::SequenceGap(WsSequenceGap::new(expected, actual)));
    }
    events.push(WsV2Event::Push(Box::new(push)));
    events
  }

  /// Decodes and processes a raw JSON text frame received from `/v2/rpc` using [`DefaultJsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[inline]
  pub fn on_text_frame(&mut self, now_ms: u64, text: &str) -> Result<Vec<WsV2Event>, DecodeError> {
    self.on_text_frame_with(&DefaultJsonCodec::default(), now_ms, text)
  }

  /// Decodes and processes a raw JSON text frame received from `/v2/rpc` using a custom [`JsonCodec`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  pub fn on_text_frame_with<C: JsonCodec>(
    &mut self,
    codec: &C,
    now_ms: u64,
    text: &str,
  ) -> Result<Vec<WsV2Event>, DecodeError> {
    match decode_ws_v2_frame_with(codec, text)? {
      WsV2InboundFrame::Response(resp) => Ok(self.on_response(now_ms, resp)),
      WsV2InboundFrame::Push(push) => Ok(self.on_push(now_ms, *push)),
    }
  }

  /// Returns the earliest timestamp in milliseconds at which [`handle_timeout`](Self::handle_timeout)
  /// or [`poll_outbound`](Self::poll_outbound) will have work to do.
  pub fn poll_timeout(&self) -> Option<u64> {
    if !self.state.is_connected() {
      return None;
    }
    let mut earliest: Option<u64> = None;
    let mut consider = |ts: u64| {
      earliest = Some(match earliest {
        Some(cur) => cur.min(ts),
        None => ts,
      });
    };

    if let Some((_, sent_ms)) = self.in_flight_ping {
      if !self.ping_timeout_signaled && self.config.client_ping_timeout_ms() > 0 {
        consider(sent_ms.saturating_add(self.config.client_ping_timeout_ms()));
      }
    } else if self.config.client_ping_interval_ms() > 0
      && let Some(last_ping) = self.last_ping_sent_ms
    {
      consider(last_ping.saturating_add(self.config.client_ping_interval_ms()));
    }

    if !self.silence_timeout_signaled
      && self.config.silence_timeout_ms() > 0
      && let Some(last_rx) = self.last_rx_ms
    {
      consider(last_rx.saturating_add(self.config.silence_timeout_ms()));
    }

    earliest
  }

  /// Evaluates keepalive and silence deadlines at `now_ms`.
  ///
  /// May enqueue a `ping` JSON-RPC request (retrieved via [`poll_outbound`](Self::poll_outbound))
  /// and/or emit [`WsV2Event::PingTimeout`] / [`WsV2Event::SilenceTimeout`].
  pub fn handle_timeout(&mut self, now_ms: u64) -> Vec<WsV2Event> {
    let mut events = Vec::new();
    if !self.state.is_connected() {
      return events;
    }

    if let Some((_, sent_ms)) = self.in_flight_ping {
      if !self.ping_timeout_signaled
        && self.config.client_ping_timeout_ms() > 0
        && now_ms >= sent_ms.saturating_add(self.config.client_ping_timeout_ms())
      {
        self.ping_timeout_signaled = true;
        events.push(WsV2Event::PingTimeout);
      }
    } else if self.config.client_ping_interval_ms() > 0
      && let Some(last_ping) = self.last_ping_sent_ms
      && now_ms >= last_ping.saturating_add(self.config.client_ping_interval_ms())
    {
      let _ = self.request_ping(now_ms);
    }

    if !self.silence_timeout_signaled
      && self.config.silence_timeout_ms() > 0
      && let Some(last_rx) = self.last_rx_ms
      && now_ms >= last_rx.saturating_add(self.config.silence_timeout_ms())
    {
      self.silence_timeout_signaled = true;
      events.push(WsV2Event::SilenceTimeout);
    }

    events
  }
}

/// Encodes a [`WsV2Request`] into a compact JSON text frame using [`DefaultJsonCodec`].
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
#[inline]
pub fn encode_ws_v2_request(request: &WsV2Request) -> Result<String, EncodeError> {
  encode_ws_v2_request_with(&DefaultJsonCodec::default(), request)
}

/// Encodes a [`WsV2Request`] into a compact JSON text frame using a custom [`JsonCodec`].
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn encode_ws_v2_request_with<C: JsonCodec>(
  codec: &C,
  request: &WsV2Request,
) -> Result<String, EncodeError> {
  let bytes = codec.encode_vec(request)?;
  String::from_utf8(bytes)
    .map_err(|_| EncodeError::InvalidParameter("JSON codec emitted non-UTF-8 bytes"))
}

/// Decodes an inbound WS v2 `/v2/rpc` text frame using [`DefaultJsonCodec`].
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
#[inline]
pub fn decode_ws_v2_frame(text: &str) -> Result<WsV2InboundFrame, DecodeError> {
  decode_ws_v2_frame_with(&DefaultJsonCodec::default(), text)
}

/// Decodes an inbound WS v2 `/v2/rpc` text frame into a typed [`WsV2InboundFrame`] using a custom
/// [`JsonCodec`].
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_ws_v2_frame_with<C: JsonCodec>(
  codec: &C,
  text: &str,
) -> Result<WsV2InboundFrame, DecodeError> {
  use core::fmt;
  use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, Visitor},
  };

  enum PeekError {
    Text(Utf8Bytes),
    RpcObject,
  }

  impl<'de> Deserialize<'de> for PeekError {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct PeekErrorVisitor;

      impl<'de> Visitor<'de> for PeekErrorVisitor {
        type Value = PeekError;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WS v2 error string or JSON-RPC error object")
        }

        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
          Ok(PeekError::Text(Utf8Bytes::copy_from_str(v)))
        }

        fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
          Ok(PeekError::Text(utf8_from_string(v)))
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
          Ok(PeekError::RpcObject)
        }
      }

      deserializer.deserialize_any(PeekErrorVisitor)
    }
  }

  #[derive(Deserialize)]
  struct FramePeek {
    #[serde(default)]
    jsonrpc: Option<Utf8Bytes>,
    #[serde(rename = "type", default)]
    event_type: Option<WsV2EventType>,
    #[serde(default)]
    error: Option<PeekError>,
    #[serde(default)]
    ts: Option<TimestampMs>,
    #[serde(default)]
    seq: Option<u64>,
    #[serde(default)]
    subscription: Option<Utf8Bytes>,
  }

  let bytes = text.as_bytes();
  let peek: FramePeek = codec.decode_slice(bytes)?;

  if peek.jsonrpc.is_some() {
    let response: WsV2Response = codec.decode_slice(bytes)?;
    return Ok(WsV2InboundFrame::Response(response));
  }

  let Some(event_type) = peek.event_type else {
    return Err(DecodeError::UnexpectedResponse(
      "WS v2 frame contained neither `jsonrpc` nor `type`",
    ));
  };

  if let Some(PeekError::Text(err_text)) = peek.error {
    let ts = peek.ts.ok_or(DecodeError::UnexpectedResponse(
      "WS v2 error push missing `ts`",
    ))?;
    let seq = peek.seq.ok_or(DecodeError::UnexpectedResponse(
      "WS v2 error push missing `seq`",
    ))?;
    let subscription = peek.subscription.ok_or(DecodeError::UnexpectedResponse(
      "WS v2 error push missing `subscription`",
    ))?;
    return Ok(WsV2InboundFrame::Push(Box::new(WsV2PushMessage::Error(
      WsV2PushError::new(event_type, ts, seq, subscription, err_text),
    ))));
  }

  let push = match event_type {
    WsV2EventType::OrderbooksSnapshot => {
      let env: WsV2PushEnvelope<WsOrderBookData> = codec.decode_slice(bytes)?;
      WsV2PushMessage::OrderbookSnapshot(Box::new(env))
    }
    WsV2EventType::OrderbooksDelta => {
      let env: WsV2PushEnvelope<WsOrderBookData> = codec.decode_slice(bytes)?;
      WsV2PushMessage::OrderbookDelta(Box::new(env))
    }
    WsV2EventType::Trades => {
      let env: WsV2PushEnvelope<OneOrMany<PublicTrade>> = codec.decode_slice(bytes)?;
      WsV2PushMessage::Trades(unwrap_one_or_many_envelope(codec, bytes, env)?)
    }
    WsV2EventType::FundingRates => {
      let env: WsV2PushEnvelope<OneOrMany<FundingRatePoint>> = codec.decode_slice(bytes)?;
      WsV2PushMessage::FundingRates(unwrap_one_or_many_envelope(codec, bytes, env)?)
    }
    WsV2EventType::PricesMark => {
      let env: WsV2PushEnvelope<WsPriceData> = codec.decode_slice(bytes)?;
      WsV2PushMessage::MarkPrice(env)
    }
    WsV2EventType::PricesIndex => {
      let env: WsV2PushEnvelope<WsPriceData> = codec.decode_slice(bytes)?;
      WsV2PushMessage::IndexPrice(env)
    }
    WsV2EventType::Candles => {
      let env: WsV2PushEnvelope<OneOrMany<Candle>> = codec.decode_slice(bytes)?;
      WsV2PushMessage::Candles(unwrap_one_or_many_envelope(codec, bytes, env)?)
    }
    WsV2EventType::AccountPosition
    | WsV2EventType::AccountOrder
    | WsV2EventType::AccountTrade
    | WsV2EventType::AccountBalance
    | WsV2EventType::AccountSpotBalance
    | WsV2EventType::AccountDeposit
    | WsV2EventType::AccountWithdrawal => {
      let msg: WsV2AccountMessage = codec.decode_slice(bytes)?;
      WsV2PushMessage::Account(Box::new(msg))
    }
    other => {
      let ts = peek
        .ts
        .ok_or(DecodeError::UnexpectedResponse("WS v2 push missing `ts`"))?;
      let seq = peek
        .seq
        .ok_or(DecodeError::UnexpectedResponse("WS v2 push missing `seq`"))?;
      let subscription = peek.subscription.ok_or(DecodeError::UnexpectedResponse(
        "WS v2 push missing `subscription`",
      ))?;
      WsV2PushMessage::Unknown(WsV2UnknownPush::new(
        other,
        ts,
        seq,
        subscription,
        None,
        Utf8Bytes::copy_from_str(text),
      ))
    }
  };

  Ok(WsV2InboundFrame::Push(Box::new(push)))
}

#[cfg(feature = "serde")]
struct OneOrMany<T>(ThinVec<T>);

#[cfg(feature = "serde")]
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for OneOrMany<T> {
  fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    use core::{fmt, marker::PhantomData};
    use serde::de::{MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer};

    struct OneOrManyVisitor<T>(PhantomData<T>);

    impl<'de, T: serde::Deserialize<'de>> Visitor<'de> for OneOrManyVisitor<T> {
      type Value = OneOrMany<T>;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object or an array of JSON objects")
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
          items.push(item);
        }
        Ok(OneOrMany(ThinVec::from_exact_iter(items)))
      }

      fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        let single = T::deserialize(MapAccessDeserializer::new(map))?;
        Ok(OneOrMany(ThinVec::from_exact_iter([single])))
      }
    }

    deserializer.deserialize_any(OneOrManyVisitor(PhantomData))
  }
}

#[cfg(feature = "serde")]
fn unwrap_one_or_many_envelope<C, T>(
  codec: &C,
  bytes: &[u8],
  parsed: WsV2PushEnvelope<OneOrMany<T>>,
) -> Result<WsV2PushEnvelope<ThinVec<T>>, DecodeError>
where
  C: JsonCodec,
  T: serde::Serialize + serde::de::DeserializeOwned,
{
  // Re-decode directly into `WsV2PushEnvelope<ThinVec<T>>` when the wire payload was already an
  // array; only synthesize the 1-element array JSON wrapper when Extended sent a bare object.
  if let Ok(direct) = codec.decode_slice::<WsV2PushEnvelope<ThinVec<T>>>(bytes) {
    return Ok(direct);
  }
  #[derive(serde::Serialize)]
  #[serde(rename_all = "camelCase")]
  struct SyntheticEnvelope<'a, U: serde::Serialize> {
    #[serde(rename = "type")]
    event_type: &'a WsV2EventType,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<&'a ThinVec<U>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a str>,
    ts: TimestampMs,
    seq: u64,
    subscription: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_snapshot: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_event_id: Option<i64>,
  }

  let data_ref = parsed.data().map(|inner| &inner.0);
  let synth = SyntheticEnvelope {
    event_type: parsed.event_type(),
    data: data_ref,
    error: parsed.error(),
    ts: parsed.ts(),
    seq: parsed.seq(),
    subscription: parsed.subscription(),
    is_snapshot: parsed.is_snapshot(),
    source_event_id: parsed.source_event_id(),
  };
  let encoded = codec
    .encode_vec(&synth)
    .map_err(|_| DecodeError::UnexpectedResponse("failed to normalize single-item WS v2 push"))?;
  codec
    .decode_slice(encoded.as_slice())
    .map_err(DecodeError::from)
}
