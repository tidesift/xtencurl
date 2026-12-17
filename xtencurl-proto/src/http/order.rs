//! Private Extended order placement (CLOB & RFQ), cancellation, mass-cancel, and dead-man's-switch
//! REST operations (`/api/v1/user/order...`).

#[cfg(feature = "serde")]
use std::string::String;

use vitrina::View;
use xtencurl_types::{
  Empty, ExternalOrderId, OrderId,
  rest::order::{MassCancelRequest, NewOrderRequest, PlacedOrder},
};

#[cfg(feature = "serde")]
use crate::{
  error::{DecodeError, EncodeError},
  http::{
    body::{EncodedBody, QueryBuilder, path_with_segment},
    codec::{JsonCodec, decode_extended_empty, decode_extended_response},
    operation::EncodedRequest,
  },
};
use crate::{http::operation::HttpOperation, network::HttpMethod, rate_limit::RateLimitBucket};

/// `POST /api/v1/user/order` — submits a signed non-RFQ perpetual or spot order (or atomic
/// cancel-replace via `cancel_id`).
///
/// Submitting an RFQ market (`Market::is_rfq() == true`) to this route returns error
/// `1009 ActionNotAllowed`; use [`PlaceRfqOrder`] instead.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceOrder {
  /// Signed Extended order placement payload.
  request: NewOrderRequest,
}

impl HttpOperation for PlaceOrder {
  type Response = PlacedOrder;
  const METHOD: HttpMethod = HttpMethod::Post;
  const RATE_LIMIT_BUCKET: RateLimitBucket = RateLimitBucket::General;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/order"),
      EncodedBody::Json(bytes),
      Self::WEIGHT,
      Self::RATE_LIMIT_BUCKET,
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

/// `POST /api/v1/user/order/rfq` — submits a signed RFQ order subject to Extended's dedicated
/// `60 req/min` RFQ order creation bucket ([`RateLimitBucket::RfqOrder`]).
///
/// Submitting a non-RFQ market (`Market::is_rfq() == false`) to this route returns error
/// `1009 ActionNotAllowed`; use [`PlaceOrder`] instead.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceRfqOrder {
  /// Signed Extended RFQ order placement payload.
  request: NewOrderRequest,
}

impl HttpOperation for PlaceRfqOrder {
  type Response = PlacedOrder;
  const METHOD: HttpMethod = HttpMethod::Post;
  const RATE_LIMIT_BUCKET: RateLimitBucket = RateLimitBucket::RfqOrder;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/order/rfq"),
      EncodedBody::Json(bytes),
      Self::WEIGHT,
      Self::RATE_LIMIT_BUCKET,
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

/// `DELETE /api/v1/user/order/{id}` — asynchronously cancels an open order by Extended order ID
/// (works for CLOB, RFQ, and spot orders).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelOrderById {
  /// Exchange-assigned snowflake order ID.
  id: OrderId,
}

impl HttpOperation for CancelOrderById {
  type Response = Empty;
  const METHOD: HttpMethod = HttpMethod::Delete;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let id_str = std::format!("{}", self.id);
    let path = path_with_segment("/api/v1/user/order/", id_str.as_str(), "");
    Ok(EncodedRequest::new(
      Self::METHOD,
      path,
      EncodedBody::Empty,
      Self::WEIGHT,
      Self::RATE_LIMIT_BUCKET,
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

/// `DELETE /api/v1/user/order?externalId=...` — asynchronously cancels an open order by
/// client-assigned external order ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct CancelOrderByExternalId {
  /// Client-assigned external order ID (`externalId`).
  #[view(new(into))]
  external_id: ExternalOrderId,
}

impl HttpOperation for CancelOrderByExternalId {
  type Response = Empty;
  const METHOD: HttpMethod = HttpMethod::Delete;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/order");
    qb.push_str("externalId", self.external_id.as_str());
    Ok(EncodedRequest::new(
      Self::METHOD,
      qb.finish(),
      EncodedBody::Empty,
      Self::WEIGHT,
      Self::RATE_LIMIT_BUCKET,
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

/// `POST /api/v1/user/order/massCancel` — asynchronously cancels multiple orders matching at least
/// one filter criterion (`order_ids`, `external_order_ids`, `markets`, or `cancel_all == Some(true)`).
///
/// Rejects empty filter payloads locally with [`EncodeError::EmptyMassCancelFilter`] before sending
/// a request that Extended would reject with error `1147`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct MassCancelOrders {
  /// Mass-cancel filter criteria.
  request: MassCancelRequest,
}

impl HttpOperation for MassCancelOrders {
  type Response = Empty;
  const METHOD: HttpMethod = HttpMethod::Post;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.is_empty_filter() {
      return Err(EncodeError::EmptyMassCancelFilter);
    }
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/order/massCancel"),
      EncodedBody::Json(bytes),
      Self::WEIGHT,
      Self::RATE_LIMIT_BUCKET,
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

/// `POST /api/v1/user/deadmanswitch?countdownTime=...` — configures or disables the account's
/// cancel-on-disconnect countdown timer (seconds; `0` disables).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SetDeadMansSwitch {
  /// Countdown duration in seconds (`0` disables the dead-man's switch).
  countdown_time_secs: u64,
}

impl SetDeadMansSwitch {
  /// Constructs a request that disables the dead-man's switch (`countdownTime=0`).
  #[inline]
  pub const fn disable() -> Self {
    Self {
      countdown_time_secs: 0,
    }
  }
}

impl HttpOperation for SetDeadMansSwitch {
  type Response = Empty;
  const METHOD: HttpMethod = HttpMethod::Post;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/deadmanswitch");
    qb.push_display("countdownTime", self.countdown_time_secs);
    Ok(EncodedRequest::new(
      Self::METHOD,
      qb.finish(),
      EncodedBody::Empty,
      Self::WEIGHT,
      Self::RATE_LIMIT_BUCKET,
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
