#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[macro_use]
mod macros;

#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> packvec::Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    packvec::Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    packvec::Utf8Bytes::copy_from_str(s.as_str())
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod utils;

/// Exact base-10 decimal seam for Extended wire values.
pub mod decimal;

/// Closed and open protocol enumerations for Extended REST and WebSocket APIs.
pub mod enums;

/// Error codes, uniform REST response envelopes, pagination, and parse/validation errors.
pub mod error;

/// Strongly-typed Extended identifiers, nonces, and unit-explicit timestamps.
pub mod ids;

/// REST `/api/v1` request and response wire models.
pub mod rest;

/// WebSocket v1 (URL-routed) and v2 (multiplexed JSON-RPC 2.0) wire models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

pub use decimal::Decimal;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use enums::{
  AccountStatus, AssetOperationStatus, AssetOperationType, DepositStatus, MarketStatus, MarketType,
  OrderStatus, OrderStatusReason, OrderType, ReferenceMarket, TradeType, TradingHours,
  TriggerPriceType, WithdrawalStatus, WsOrderBookEventType, WsV1EventType, WsV2EventType,
};
pub use enums::{
  ApiStatus, CandleInterval, CandleType, OpenInterestInterval, OrderPriceType, OrderSortBy,
  OrderTpslType, PositionSide, SelfTradeProtectionLevel, Side, TimeInForce, TriggerDirection,
  WsV2BookDepth, WsV2CandleType, WsV2Method, WsV2PriceType,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiError, ApiResponse, EnvelopeError, ResponseEnvelope};
pub use error::{Empty, ErrorCode, Pagination};
pub use ids::{
  AccountId, AssetId, BuilderId, ClientId, Cursor, Nonce, OrderId, TimestampMs, TimestampSec,
  TradeId, VaultId,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ids::{AssetName, EvmAddress, ExternalOrderId, MarketName, StarkFeltHex};
pub use packvec::{ThinVec, Utf8Bytes};

#[cfg(test)]
mod tests;
