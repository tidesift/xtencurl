//! Transport-blind WebSocket v1 & v2 state machines, handshake descriptors, and L2 order book.

/// Deterministic L2 order book state applier supporting Extended `SNAPSHOT` and `DELTA` frames.
pub mod book;
/// WebSocket keepalive, silence-detection, and handshake header types.
pub mod limits;
/// Transport-blind WebSocket v1 URL-routed stream state machine (`seq` starts at `1`).
pub mod v1;
/// Transport-blind WebSocket v2 multiplexed JSON-RPC 2.0 session state machine (`seq` starts at `0`).
pub mod v2;

pub use book::{BookMarketMismatch, L2BookError, L2BookState};
pub use limits::{
  DEFAULT_CLIENT_PING_INTERVAL_MS, DEFAULT_CLIENT_PING_TIMEOUT_MS, DEFAULT_MAX_SUBSCRIPTIONS,
  DEFAULT_OUTBOUND_MAX_PER_MIN, DEFAULT_SILENCE_TIMEOUT_MS, SERVER_PING_INTERVAL_MS,
  SERVER_PONG_TIMEOUT_MS, WsHandshakeRequest, WsSessionConfig,
};
pub use v1::{WsSequenceGap, WsV1AccountEvent, WsV1Event, WsV1Session, WsV1State};
pub use v2::{
  WsV2Event, WsV2InboundFrame, WsV2PushError, WsV2PushMessage, WsV2RpcFailure, WsV2RpcSession,
  WsV2State, WsV2UnknownPush,
};
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use v2::{
  decode_ws_v2_frame, decode_ws_v2_frame_with, encode_ws_v2_request, encode_ws_v2_request_with,
};
