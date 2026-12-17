#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Pure Extended (XTEN) wire data models.
pub use xtencurl_types as types;

#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> xtencurl_types::Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    xtencurl_types::Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    xtencurl_types::Utf8Bytes::copy_from_str(s.as_str())
  }
}

/// Transport-blind API key credentials and zero-crypto two-phase settlement signing boundaries.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod auth;
/// Configurable and validated Extended REST/WebSocket endpoint URLs and `User-Agent` settings.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod endpoints;
/// Protocol encoding, response decoding, and endpoint configuration errors.
pub mod error;
/// Transport-blind Extended REST `/api/v1` operations, request encoding, and envelope decoding.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod http;
/// Extended networks, canonical hosts, SNIP-12/EIP-712 domain constants, and HTTP methods.
pub mod network;
/// Deterministic settlement nonce generation and Extended expiration buffer calculations.
pub mod nonce;
/// Deterministic rolling-window rate-limit budgets for Extended REST and RFQ buckets.
pub mod rate_limit;
/// Transport-blind WebSocket v1 & v2 state machines, handshakes, and L2 order book applier.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use auth::{
  ApiKey, ApiKeySource, OrderSettlementInput, SettlementSigner, TransferSettlementInput,
  WithdrawalSettlementInput,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use endpoints::{EndpointOptions, Endpoints};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::HttpStatusError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use error::JsonError;
pub use error::{
  DecodeError, EncodeError, EndpointConfigError, EndpointUrlField, InvalidEndpointUrlReason,
};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use http::{DefaultJsonCodec, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use http::{EncodedBody, EncodedRequest, HttpOperation, Paginated};
pub use network::{
  DEFAULT_USER_AGENT, HttpMethod, MAINNET_EIP712_DOMAIN, MAINNET_ONBOARDING_URL, MAINNET_REST_URL,
  MAINNET_STARKNET_CHAIN_ID, MAINNET_WS_HOST_URL, MAINNET_WS_V1_BASE_URL, MAINNET_WS_V2_RPC_URL,
  Network, SNIP12_DOMAIN_NAME, SNIP12_DOMAIN_REVISION, SNIP12_DOMAIN_VERSION, StarknetDomainInfo,
  TESTNET_EIP712_DOMAIN, TESTNET_ONBOARDING_URL, TESTNET_REST_URL, TESTNET_STARKNET_CHAIN_ID,
  TESTNET_WS_HOST_URL, TESTNET_WS_V1_BASE_URL, TESTNET_WS_V2_RPC_URL, USER_AGENT_HEADER,
  WS_V1_PATH_PREFIX, WS_V2_RPC_PATH, X_API_KEY_HEADER,
};
pub use nonce::{
  NonceGenerator, ORDER_EXPIRATION_BUFFER_SECS, TRANSFER_EXPIRATION_BUFFER_SECS,
  WITHDRAWAL_EXPIRATION_BUFFER_SECS, WITHDRAWAL_MIN_EXPIRATION_SECS, is_valid_withdrawal_expiry,
  order_settlement_expiry_secs, transfer_settlement_expiry_secs, withdrawal_settlement_expiry_secs,
};
pub use rate_limit::{
  DEFAULT_RATE_LIMIT_PER_MIN, DEFAULT_WINDOW_MS, ExtendedRateLimiter, RFQ_ORDER_RATE_LIMIT_PER_MIN,
  RateLimitBucket, RateLimitBudget, RateLimitConfig, RateLimitTier, TIER1_RATE_LIMIT_PER_MIN,
  TIER2_RATE_LIMIT_PER_MIN, TIER3_RATE_LIMIT_PER_MIN,
};

#[cfg(test)]
mod tests;
