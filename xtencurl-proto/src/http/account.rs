//! Private Extended account, collateral/spot balance, position, order read, trade fill,
//! funding payment, fee schedule, leverage, rebate, and asset operation REST operations.

#[cfg(feature = "serde")]
use std::string::String;

use vitrina::View;
use xtencurl_types::{
  AccountId, AssetOperationStatus, AssetOperationType, BuilderId, Cursor, Empty, ExternalOrderId,
  MarketName, OrderId, OrderSortBy, OrderType, PositionSide, Side, ThinVec, TimestampMs, TradeType,
  Utf8Bytes,
  rest::{
    account::{
      AccountInfo, AssetOperation, Balance, FundingPayment, HistoricalPosition, LeverageSetting,
      Position, RebatesStats, SpotBalance, TradingFee, UpdateAccountInfoRequest,
    },
    order::{AccountTrade, Order},
  },
};

#[cfg(feature = "serde")]
use crate::{
  error::{DecodeError, EncodeError},
  http::{
    body::{EncodedBody, QueryBuilder, path_with_segment},
    codec::{
      JsonCodec, decode_extended_empty, decode_extended_paginated, decode_extended_response,
    },
    operation::EncodedRequest,
  },
  rate_limit::RateLimitBucket,
};
use crate::{
  http::{codec::Paginated, operation::HttpOperation},
  network::HttpMethod,
};

/// `GET /api/v1/user/account/info` — authenticated account metadata (`l2Key`, `l2Vault`, status,
/// client ID, bridge address).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetAccountInfo;

impl HttpOperation for GetAccountInfo {
  type Response = AccountInfo;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/account/info"),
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

/// `PATCH /api/v1/user/account/info` — updates mutable account metadata (such as description).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct UpdateAccountInfo {
  /// Account metadata update payload.
  request: UpdateAccountInfoRequest,
}

impl HttpOperation for UpdateAccountInfo {
  type Response = Empty;
  const METHOD: HttpMethod = HttpMethod::Patch;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/account/info"),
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
    decode_extended_empty(codec, status, body)
  }
}

/// `GET /api/v1/user/accounts` — lists all sub-accounts (up to 10 per wallet).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetAccounts;

impl HttpOperation for GetAccounts {
  type Response = ThinVec<AccountInfo>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/accounts"),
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

/// `GET /api/v1/user/balance` — account collateral balance, equity, margin, and spot contribution.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetBalance;

impl HttpOperation for GetBalance {
  type Response = Balance;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/balance"),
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

/// `GET /api/v1/user/spot/balances` — per-asset spot holdings (`SpotBalance::updated_at` is in
/// Unix seconds).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(const, attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotBalances {
  /// Optional target sub-account identifier (`accountId`).
  #[view(option, default(value = None))]
  account_id: Option<AccountId>,
}

impl HttpOperation for GetSpotBalances {
  type Response = ThinVec<SpotBalance>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/spot/balances");
    qb.push_opt_display("accountId", self.account_id);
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

/// `GET /api/v1/user/assetOperations` — deposit, withdrawal, transfer, and faucet claim history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetAssetOperations {
  /// Optional operation identifier filter (`id=...`).
  #[view(option, default(value = None))]
  id: Option<Utf8Bytes>,
  /// Optional operation type filter (`type=...`, repeated).
  #[view(default)]
  operation_types: ThinVec<AssetOperationType>,
  /// Optional operation status filter (`status=...`, repeated).
  #[view(default)]
  statuses: ThinVec<AssetOperationStatus>,
  /// Optional inclusive lower bound timestamp in Unix milliseconds (`startTime`).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional inclusive upper bound timestamp in Unix milliseconds (`endTime`).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetAssetOperations {
  type Response = Paginated<ThinVec<AssetOperation>>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/assetOperations");
    qb.push_opt_str("id", self.id.as_ref().map(Utf8Bytes::as_str))
      .push_many_str(
        "type",
        self.operation_types.iter().map(AssetOperationType::as_str),
      )
      .push_many_str(
        "status",
        self.statuses.iter().map(AssetOperationStatus::as_str),
      )
      .push_opt_display("startTime", self.start_time)
      .push_opt_display("endTime", self.end_time)
      .push_opt_display("cursor", self.cursor)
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

/// `GET /api/v1/user/positions` — active perpetual positions (spot never creates positions).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetPositions {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional position direction filter (`side=LONG|SHORT`).
  #[view(option, default(value = None))]
  side: Option<PositionSide>,
}

impl HttpOperation for GetPositions {
  type Response = ThinVec<Position>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/positions");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_str("side", self.side.as_ref().map(PositionSide::as_str));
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

/// `GET /api/v1/user/positions/history` — paginated closed / historical perpetual positions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetPositionsHistory {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional position direction filter (`side=LONG|SHORT`).
  #[view(option, default(value = None))]
  side: Option<PositionSide>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetPositionsHistory {
  type Response = Paginated<ThinVec<HistoricalPosition>>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/positions/history");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_str("side", self.side.as_ref().map(PositionSide::as_str))
      .push_opt_display("cursor", self.cursor)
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

/// `GET /api/v1/user/orders` — currently open or untriggered orders (mixed perpetual and spot).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetOpenOrders {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional order execution type filter (`type=LIMIT|MARKET|CONDITIONAL|TPSL|TWAP`).
  #[view(option, default(value = None))]
  order_type: Option<OrderType>,
  /// Optional order direction filter (`side=BUY|SELL`).
  #[view(option, default(value = None))]
  side: Option<Side>,
}

impl HttpOperation for GetOpenOrders {
  type Response = ThinVec<Order>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/orders");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_str("type", self.order_type.as_ref().map(OrderType::as_str))
      .push_opt_str("side", self.side.as_ref().map(Side::as_str));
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

/// `GET /api/v1/user/orders/history` — paginated historical order records.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetOrdersHistory {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional order execution type filter (`type=...`).
  #[view(option, default(value = None))]
  order_type: Option<OrderType>,
  /// Optional order direction filter (`side=BUY|SELL`).
  #[view(option, default(value = None))]
  side: Option<Side>,
  /// Optional exchange order ID filter (`id=...`).
  #[view(option, default(value = None))]
  id: Option<OrderId>,
  /// Optional client external order ID filter (`externalId=...`).
  #[view(option, default(value = None))]
  external_id: Option<ExternalOrderId>,
  /// Optional sort key (`sortBy=ID|UPDATED_AT`).
  #[view(option, default(value = None))]
  sort_by: Option<OrderSortBy>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetOrdersHistory {
  type Response = Paginated<ThinVec<Order>>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/orders/history");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_str("type", self.order_type.as_ref().map(OrderType::as_str))
      .push_opt_str("side", self.side.as_ref().map(Side::as_str))
      .push_opt_display("id", self.id)
      .push_opt_str(
        "externalId",
        self.external_id.as_ref().map(ExternalOrderId::as_str),
      )
      .push_opt_str("sort", self.sort_by.as_ref().map(OrderSortBy::as_str))
      .push_opt_display("cursor", self.cursor)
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

/// `GET /api/v1/user/orders/{id}` — fetches a single order by exchange snowflake ID.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderById {
  /// Exchange-assigned snowflake order ID.
  id: OrderId,
}

impl HttpOperation for GetOrderById {
  type Response = Order;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let id_str = std::format!("{}", self.id);
    let path = path_with_segment("/api/v1/user/orders/", id_str.as_str(), "");
    Ok(EncodedRequest::new(
      Self::METHOD,
      path,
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

/// `GET /api/v1/user/orders/external/{externalId}` — fetches orders matching a client external ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct GetOrdersByExternalId {
  /// Client-assigned external order ID.
  #[view(new(into))]
  external_id: ExternalOrderId,
}

impl HttpOperation for GetOrdersByExternalId {
  type Response = ThinVec<Order>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = path_with_segment(
      "/api/v1/user/orders/external/",
      self.external_id.as_str(),
      "",
    );
    Ok(EncodedRequest::new(
      Self::METHOD,
      path,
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

/// `GET /api/v1/user/trades` — paginated account trade fills (mixed perpetual and spot).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetAccountTrades {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional trade execution classification filter (`type=TRADE|LIQUIDATION|DELEVERAGE`).
  #[view(option, default(value = None))]
  trade_type: Option<TradeType>,
  /// Optional fill side filter (`side=BUY|SELL`).
  #[view(option, default(value = None))]
  side: Option<Side>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetAccountTrades {
  type Response = Paginated<ThinVec<AccountTrade>>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/trades");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_str("type", self.trade_type.as_ref().map(TradeType::as_str))
      .push_opt_str("side", self.side.as_ref().map(Side::as_str))
      .push_opt_display("cursor", self.cursor)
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

/// `GET /api/v1/user/funding/history` — paginated account perpetual funding payments.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetUserFundingHistory {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional position side filter (`side=LONG|SHORT`).
  #[view(option, default(value = None))]
  side: Option<PositionSide>,
  /// Optional inclusive lower bound timestamp in Unix milliseconds (`startTime`).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetUserFundingHistory {
  type Response = Paginated<ThinVec<FundingPayment>>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/funding/history");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_str("side", self.side.as_ref().map(PositionSide::as_str))
      .push_opt_display("startTime", self.start_time)
      .push_opt_display("cursor", self.cursor)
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

/// `GET /api/v1/user/rebates/stats` — maker and referral rebate statistics.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetRebatesStats;

impl HttpOperation for GetRebatesStats {
  type Response = RebatesStats;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/rebates/stats"),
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

/// `GET /api/v1/user/leverage` — current configured leverage per market (always `"1"` for spot).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetLeverage {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
}

impl HttpOperation for GetLeverage {
  type Response = ThinVec<LeverageSetting>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/leverage");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str));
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

/// `PATCH /api/v1/user/leverage` — updates leverage for a market (spot markets accept `"1"` only).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct UpdateLeverage {
  /// Target market and new leverage multiplier.
  setting: LeverageSetting,
}

impl HttpOperation for UpdateLeverage {
  type Response = Empty;
  const METHOD: HttpMethod = HttpMethod::Patch;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = codec.encode_vec(&self.setting)?;
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/user/leverage"),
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
    match decode_extended_empty(codec, status, body) {
      Err(error @ DecodeError::Json(_)) => {
        decode_extended_response::<_, LeverageSetting>(codec, status, body)
          .map(|_| Empty)
          .or(Err(error))
      }
      result => result,
    }
  }
}

/// `GET /api/v1/user/fees` — per-market maker, taker, and optional dynamic builder fee schedule.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetTradingFees {
  /// Optional market symbol filter (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional Extended Builder Program ID to query `builderFeeRate` cap (`builderId=...`).
  #[view(option, default(value = None))]
  builder_id: Option<BuilderId>,
}

impl HttpOperation for GetTradingFees {
  type Response = ThinVec<TradingFee>;
  const METHOD: HttpMethod = HttpMethod::Get;
  const REQUIRES_AUTH: bool = true;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/user/fees");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_display("builderId", self.builder_id);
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
