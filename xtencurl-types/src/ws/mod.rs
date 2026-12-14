//! WebSocket v1 (URL-routed) and v2 (multiplexed JSON-RPC 2.0) wire models.

/// WebSocket v1 URL-routed stream models (`/stream.extended.exchange/v1/...`).
pub mod v1;

/// WebSocket v2 multiplexed JSON-RPC 2.0 stream models (`/stream.extended.exchange/v2/rpc`).
pub mod v2;
