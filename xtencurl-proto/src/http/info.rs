//! Public Extended market data, info, asset, XVS vault, and interest rate REST operations.

#[cfg(feature = "serde")]
use std::string::String;

use vitrina::View;
use xtencurl_types::{
  AssetName, CandleInterval, CandleType, Cursor, Decimal, MarketName, MarketStatus, MarketType,
  OpenInterestInterval, ThinVec, TimestampMs, Utf8Bytes,
  rest::info::{
    Asset, Candle, ExchangeSettings, FundingRatePoint, InterestRateCurvesResponse,
    LatestInterestRateCurveResponse, Market, MarketStats, MarketStatsRow, OpenInterestPoint,
    OrderBookSnapshot, PublicTrade, StarknetConfig, SystemStatus, VaultPerformance, VaultSummary,
  },
};

#[cfg(feature = "serde")]
use crate::{
  error::{DecodeError, EncodeError},
  http::{
    body::{EncodedBody, QueryBuilder, path_with_segment},
    codec::{JsonCodec, decode_extended_paginated, decode_extended_response},
    operation::EncodedRequest,
  },
  rate_limit::RateLimitBucket,
};
use crate::{
  http::{codec::Paginated, operation::HttpOperation},
  network::HttpMethod,
};

/// `GET /api/v1/info/markets` — lists perpetual and spot markets with optional filtering and
/// cursor pagination.
///
/// Extended ignores `market_type`, `category`, `status`, `cursor`, and `limit` when one or more
/// explicit `markets` are provided, and emits `pagination` only when `limit` is set.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetMarkets {
  /// Optional explicit market symbols (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
  /// Optional instrument class filter (`type=PERPETUAL|SPOT`).
  #[view(option, default(value = None))]
  market_type: Option<MarketType>,
  /// Optional market category filter (for example, `"Crypto"` or `"TradFi"`).
  #[view(option, default(value = None))]
  category: Option<Utf8Bytes>,
  /// Optional lifecycle status filter (`status=ACTIVE|...`).
  #[view(option, default(value = None))]
  status: Option<MarketStatus>,
  /// Optional pagination cursor (numeric offset on `/info/markets`).
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetMarkets {
  type Response = Paginated<ThinVec<Market>>;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/info/markets");
    qb.push_many_str("market", self.markets.iter().map(MarketName::as_str))
      .push_opt_str("type", self.market_type.as_ref().map(MarketType::as_str))
      .push_opt_str("category", self.category.as_ref().map(Utf8Bytes::as_str))
      .push_opt_str("status", self.status.as_ref().map(MarketStatus::as_str))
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

/// `GET /api/v1/info/markets/stats` — bulk market ticker, funding, and open interest statistics.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetMarketsStats {
  /// Optional explicit market symbols (`market=...`, repeated).
  #[view(default)]
  markets: ThinVec<MarketName>,
}

impl HttpOperation for GetMarketsStats {
  type Response = ThinVec<MarketStatsRow>;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/info/markets/stats");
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

/// `GET /api/v1/info/markets/{market}/stats` — single-market ticker, funding, and ADL snapshot.
///
/// **Live quirk:** Extended returns HTTP 200 OK with all-zero [`MarketStats`] for unknown market
/// symbols instead of 404/1001. Validate symbols against [`GetMarkets`] when strict existence
/// checks are needed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct GetMarketStats {
  /// Target market symbol.
  #[view(new(into))]
  market: MarketName,
}

impl HttpOperation for GetMarketStats {
  type Response = MarketStats;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = path_with_segment("/api/v1/info/markets/", self.market.as_str(), "/stats");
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

/// `GET /api/v1/info/markets/{market}/orderbook` — REST order book snapshot.
///
/// For RFQ markets this endpoint returns the indicative book only; the real resting RFQ book is
/// exposed exclusively over WebSocket (`/orderbooks/rfq/{market}` or WS v2 `rfqOnly: true`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct GetOrderBook {
  /// Target market symbol.
  #[view(new(into))]
  market: MarketName,
}

impl HttpOperation for GetOrderBook {
  type Response = OrderBookSnapshot;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = path_with_segment("/api/v1/info/markets/", self.market.as_str(), "/orderbook");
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

/// `GET /api/v1/info/markets/{market}/trades` — recent public executed trades.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct GetPublicTrades {
  /// Target market symbol.
  #[view(new(into))]
  market: MarketName,
}

impl HttpOperation for GetPublicTrades {
  type Response = ThinVec<PublicTrade>;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = path_with_segment("/api/v1/info/markets/", self.market.as_str(), "/trades");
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

/// `GET /api/v1/info/candles/{market}/{candleType}` — historical OHLC(V) candles.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetCandles {
  /// Target market symbol.
  #[view(new(into))]
  market: MarketName,
  /// Candle series (`trades`, `mark-prices`, or `index-prices`).
  candle_type: CandleType,
  /// ISO-8601 bar interval (`PT1M`..=`P30D`).
  interval: CandleInterval,
  /// Maximum number of bars to return (required by Extended).
  limit: u32,
  /// Optional upper bound timestamp in Unix milliseconds (`endTime`).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
}

impl HttpOperation for GetCandles {
  type Response = ThinVec<Candle>;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut path = path_with_segment("/api/v1/info/candles/", self.market.as_str(), "/");
    path.push_str(self.candle_type.as_str());
    let mut qb = QueryBuilder::new(path.as_str());
    qb.push_str("interval", self.interval.as_str())
      .push_display("limit", self.limit)
      .push_opt_display("endTime", self.end_time);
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

/// `GET /api/v1/info/{market}/funding` — historical perpetual funding rates.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetFundingHistory {
  /// Target perpetual market symbol.
  #[view(new(into))]
  market: MarketName,
  /// Inclusive lower bound timestamp in Unix milliseconds (`startTime`).
  start_time: TimestampMs,
  /// Inclusive upper bound timestamp in Unix milliseconds (`endTime`).
  end_time: TimestampMs,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetFundingHistory {
  type Response = Paginated<ThinVec<FundingRatePoint>>;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = path_with_segment("/api/v1/info/", self.market.as_str(), "/funding");
    let mut qb = QueryBuilder::new(path.as_str());
    qb.push_display("startTime", self.start_time)
      .push_display("endTime", self.end_time)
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

/// `GET /api/v1/info/{market}/open-interests` — historical open interest series (`PT1H` or `P1D`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetOpenInterests {
  /// Target perpetual market symbol.
  #[view(new(into))]
  market: MarketName,
  /// Valid ISO-8601 open interest interval (`PT1H` or `P1D`).
  interval: OpenInterestInterval,
  /// Inclusive lower bound timestamp in Unix milliseconds (`startTime`).
  start_time: TimestampMs,
  /// Inclusive upper bound timestamp in Unix milliseconds (`endTime`).
  end_time: TimestampMs,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetOpenInterests {
  type Response = Paginated<ThinVec<OpenInterestPoint>>;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = path_with_segment("/api/v1/info/", self.market.as_str(), "/open-interests");
    let mut qb = QueryBuilder::new(path.as_str());
    qb.push_str("interval", self.interval.as_str())
      .push_display("startTime", self.start_time)
      .push_display("endTime", self.end_time)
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

/// `GET /api/v1/info/assets` — lists collateral, synthetic, and spot assets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetAssets {
  /// Optional instrument class filter (`type=PERPETUAL|SPOT`).
  #[view(option, default(value = None))]
  asset_type: Option<MarketType>,
  /// Optional explicit asset symbol filter (`name=...`, repeated).
  #[view(default)]
  names: ThinVec<AssetName>,
}

impl HttpOperation for GetAssets {
  type Response = ThinVec<Asset>;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/info/assets");
    qb.push_opt_str("type", self.asset_type.as_ref().map(MarketType::as_str))
      .push_many_str("name", self.names.iter().map(AssetName::as_str));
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

/// `GET /api/v1/info/assets/{asset}/price` — returns the index price of an asset (`"0"` for
/// unpriced assets).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(attrs(inline)))]
pub struct GetAssetPrice {
  /// Target asset symbol (for example, `"XVS"` or `"BTCSPOT"`).
  #[view(new(into))]
  asset: AssetName,
}

impl HttpOperation for GetAssetPrice {
  type Response = Decimal;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = path_with_segment("/api/v1/info/assets/", self.asset.as_str(), "/price");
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

/// `GET /api/v1/info/status` — exchange health and operational status.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetSystemStatus;

impl HttpOperation for GetSystemStatus {
  type Response = SystemStatus;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/info/status"),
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

/// `GET /api/v1/info/settings` — global exchange settings (contracts, default fees, builder cap).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetExchangeSettings;

impl HttpOperation for GetExchangeSettings {
  type Response = ExchangeSettings;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/info/settings"),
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

/// `GET /api/v1/info/starknet` — Starknet SNIP-12 signing domain and settlement contract metadata.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetStarknetConfig;

impl HttpOperation for GetStarknetConfig {
  type Response = StarknetConfig;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/info/starknet"),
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

/// `GET /api/v1/vault/public/summary` — public XVS liquidity vault summary metrics.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct GetVaultSummary;

impl HttpOperation for GetVaultSummary {
  type Response = VaultSummary;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      Self::METHOD,
      String::from("/api/v1/vault/public/summary"),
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

/// `GET /api/v1/vault/public/performance` — public XVS liquidity vault performance summary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetVaultPerformance {
  /// Performance window (`"WEEK"`, `"MONTH"`, `"YEAR"`, or `"ALL"`).
  #[view(option, default(value = None))]
  interval: Option<Utf8Bytes>,
}

impl HttpOperation for GetVaultPerformance {
  type Response = VaultPerformance;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/vault/public/performance");
    qb.push_opt_str("interval", self.interval.as_ref().map(Utf8Bytes::as_str));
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

/// `GET /api/v1/interest/info/rate-curves` — historical money-market interest rate curves.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetInterestRateCurves {
  /// Lookback interval (`"DAY"`, `"WEEK"`, `"MONTH"`, `"YEAR"`, or `"ALL"`).
  #[view(option, default(value = None))]
  interval: Option<Utf8Bytes>,
  /// Optional asset symbol filter (`asset=...`).
  #[view(option, default(value = None))]
  asset: Option<AssetName>,
  /// Optional inclusive lower bound timestamp in Unix milliseconds (`startTime`).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional inclusive upper bound timestamp in Unix milliseconds (`endTime`).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetInterestRateCurves {
  type Response = InterestRateCurvesResponse;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/interest/info/rate-curves");
    qb.push_opt_str("interval", self.interval.as_ref().map(Utf8Bytes::as_str))
      .push_opt_str("asset", self.asset.as_ref().map(AssetName::as_str))
      .push_opt_display("startTime", self.start_time)
      .push_opt_display("endTime", self.end_time)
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
    decode_extended_response(codec, status, body)
  }
}

/// `GET /api/v1/interest/info/latest-rate-curves` — latest money-market interest rate curves.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(attrs(inline)))]
pub struct GetLatestInterestRateCurves {
  /// Optional asset symbol filter (`asset=...`).
  #[view(option, default(value = None))]
  asset: Option<AssetName>,
}

impl HttpOperation for GetLatestInterestRateCurves {
  type Response = LatestInterestRateCurveResponse;
  const METHOD: HttpMethod = HttpMethod::Get;

  #[cfg(feature = "serde")]
  fn encode_request_with<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut qb = QueryBuilder::new("/api/v1/interest/info/latest-rate-curves");
    qb.push_opt_str("asset", self.asset.as_ref().map(AssetName::as_str));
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
