//! Extended Builder Program REST operations (`/api/v1/info/builder/dashboard` and
//! `/api/v1/builder/trades`).

#[cfg(feature = "serde")]
use std::string::String;

use vitrina::View;
use xtencurl_types::{
  Cursor, ThinVec,
  rest::builder::{BuilderDashboard, BuilderTrade},
};

#[cfg(feature = "serde")]
use crate::{
  error::{DecodeError, EncodeError},
  http::{
    body::{EncodedBody, QueryBuilder},
    codec::{JsonCodec, decode_extended_paginated, decode_extended_response},
    operation::EncodedRequest,
  },
  rate_limit::RateLimitBucket,
};
use crate::{
  http::{codec::Paginated, operation::HttpOperation},
  network::HttpMethod,
};

/// `GET /api/v1/info/builder/dashboard` — public aggregated all-time, rolling (`day`, `week`,
/// `month`), and daily (`YYYY-MM-DD`) Builder Program statistics (no `X-Api-Key` required).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetBuilderDashboard;

impl HttpOperation for GetBuilderDashboard {
  type Response = BuilderDashboard;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/info/builder/dashboard"),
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

/// `GET /api/v1/builder/trades` — paginated builder-attributed trade fills (newest first, default
/// and cap `1000`, requires `X-Api-Key`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(const, attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetBuilderTrades {
  /// Optional opaque pagination cursor (last trade ID from the prior page).
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size (default and maximum `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetBuilderTrades {
  type Response = Paginated<ThinVec<BuilderTrade>>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/builder/trades");
    qb.push_opt_display("cursor", self.cursor)
      .push_opt_display("limit", self.limit);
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
    decode_extended_paginated(codec, status, body)
  }
}
