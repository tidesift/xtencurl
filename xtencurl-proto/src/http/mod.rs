//! Transport-blind Extended REST `/api/v1` operations, request encoding, and envelope decoding.

/// Private account, balance, position, order read, fill, funding, fee, leverage, and asset
/// operation endpoints (`/api/v1/user/...`).
pub mod account;
/// Wire-ready HTTP body and RFC 3986 query-string builder.
pub mod body;
/// Extended Builder Program dashboard and attributed trades operations.
pub mod builder;
/// Pluggable JSON codec seam, pagination container, and Extended REST envelope decoders.
pub mod codec;
/// Public market data, info, asset, vault, and interest rate operations.
pub mod info;
/// Wire-ready [`EncodedRequest`] and [`HttpOperation`] trait.
pub mod operation;
/// Private CLOB/RFQ order placement, cancellation, mass-cancel, and dead-man's-switch operations.
pub mod order;
/// Private sub-account transfer, Starknet/Arc withdrawal, and bridge operations.
pub mod transfer;

pub use body::{EncodedBody, QueryBuilder};
pub use codec::Paginated;
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use codec::{
  DefaultJsonCodec, JsonCodec, SerdeJson, decode_extended_empty, decode_extended_paginated,
  decode_extended_response,
};
pub use operation::{EncodedRequest, HttpOperation};
