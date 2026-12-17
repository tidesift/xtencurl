//! Private Extended sub-account transfer, Starknet/Arc withdrawal, and bridge REST operations.

#[cfg(feature = "serde")]
use std::string::String;

use vitrina::View;
use xtencurl_types::{
  Decimal, Empty, Utf8Bytes,
  rest::transfer::{
    BridgeConfig, BridgeQuote, TransferRequest, TransferResponse, WithdrawalRequest,
    WithdrawalResponse,
  },
};

#[cfg(feature = "serde")]
use crate::{
  error::{DecodeError, EncodeError},
  http::{
    body::{EncodedBody, QueryBuilder},
    codec::{JsonCodec, decode_extended_empty, decode_extended_response},
    operation::EncodedRequest,
  },
  rate_limit::RateLimitBucket,
};
use crate::{http::operation::HttpOperation, network::HttpMethod};

/// `POST /api/v1/user/transfer` — submits a signed internal sub-account transfer (`TransferArgs`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CreateTransfer {
  /// Signed sub-account transfer payload.
  request: TransferRequest,
}

impl HttpOperation for CreateTransfer {
  type Response = TransferResponse;
  const METHOD: HttpMethod = HttpMethod::Post;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/transfer"),
      EncodedBody::Json(bytes),
      Self::WEIGHT,
      RateLimitBucket::General,
    ))
  }

  #[cfg(feature = "serde")]
  fn decode_response_with<C: JsonCodec>(
    &self,
    codec: &C,
    status: u16,
    body: &[u8],
  ) -> Result<Self::Response, DecodeError> {
    decode_extended_response(codec, status, body)
  }
}

/// `POST /api/v1/user/withdrawal` — submits a signed Starknet/Arc or bridge withdrawal
/// (`WithdrawArgs`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CreateWithdrawal {
  /// Signed withdrawal payload.
  request: WithdrawalRequest,
}

impl HttpOperation for CreateWithdrawal {
  type Response = WithdrawalResponse;
  const METHOD: HttpMethod = HttpMethod::Post;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/withdrawal"),
      EncodedBody::Json(bytes),
      Self::WEIGHT,
      RateLimitBucket::General,
    ))
  }

  #[cfg(feature = "serde")]
  fn decode_response_with<C: JsonCodec>(
    &self,
    codec: &C,
    status: u16,
    body: &[u8],
  ) -> Result<Self::Response, DecodeError> {
    decode_extended_response(codec, status, body)
  }
}

/// `GET /api/v1/user/bridge/config` — lists supported EVM/Arc bridge chains and contract addresses.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetBridgeConfig;

impl HttpOperation for GetBridgeConfig {
  type Response = BridgeConfig;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/bridge/config"),
      EncodedBody::Empty,
      Self::WEIGHT,
      RateLimitBucket::General,
    ))
  }

  #[cfg(feature = "serde")]
  fn decode_response_with<C: JsonCodec>(
    &self,
    codec: &C,
    status: u16,
    body: &[u8],
  ) -> Result<Self::Response, DecodeError> {
    decode_extended_response(codec, status, body)
  }
}

/// `GET /api/v1/user/bridge/quote` — requests a fast-bridge fee quote between `chain_in` and
/// `chain_out` for `amount`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct GetBridgeQuote {
  /// Source chain identifier (for example, `"STRK"` or `"ARC"`).
  #[view(new(into))]
  chain_in: Utf8Bytes,
  /// Destination chain identifier (for example, `"ARB"`, `"BASE"`, `"ETH"`).
  #[view(new(into))]
  chain_out: Utf8Bytes,
  /// Human-readable decimal amount to bridge.
  amount: Decimal,
}

impl HttpOperation for GetBridgeQuote {
  type Response = BridgeQuote;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/bridge/quote");
    qb.push_str("chainIn", self.chain_in.as_str())
      .push_str("chainOut", self.chain_out.as_str())
      .push_display("amount", self.amount);
    Ok(EncodedRequest::new(
      Self::METHOD,
      qb.finish(),
      EncodedBody::Empty,
      Self::WEIGHT,
      RateLimitBucket::General,
    ))
  }

  #[cfg(feature = "serde")]
  fn decode_response_with<C: JsonCodec>(
    &self,
    codec: &C,
    status: u16,
    body: &[u8],
  ) -> Result<Self::Response, DecodeError> {
    decode_extended_response(codec, status, body)
  }
}

/// `POST /api/v1/user/bridge/quote?id=...` — commits a bridge quote before submitting
/// [`CreateWithdrawal`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct CommitBridgeQuote {
  /// Quote identifier returned by [`GetBridgeQuote`].
  #[view(new(into))]
  quote_id: Utf8Bytes,
}

impl HttpOperation for CommitBridgeQuote {
  type Response = Empty;
  const METHOD: HttpMethod = HttpMethod::Post;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/bridge/quote");
    qb.push_str("id", self.quote_id.as_str());
    Ok(EncodedRequest::new(
      Self::METHOD,
      qb.finish(),
      EncodedBody::Empty,
      Self::WEIGHT,
      RateLimitBucket::General,
    ))
  }

  #[cfg(feature = "serde")]
  fn decode_response_with<C: JsonCodec>(
    &self,
    codec: &C,
    status: u16,
    body: &[u8],
  ) -> Result<Self::Response, DecodeError> {
    decode_extended_empty(codec, status, body)
  }
}
