//! Public info, market data, asset, vault, and interest rate wire models.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{MarketStatus, MarketType, ReferenceMarket, Side, TradeType, TradingHours},
  ids::{AssetId, AssetName, EvmAddress, MarketName, StarkFeltHex, TimestampMs, TradeId},
};

/// Single auto-deleveraging (ADL) ranking threshold inside [`DeleverageLevels`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DeleverageLevel {
  /// ADL priority bucket level (`1..=5`).
  level: u32,
  /// Lower bound of the ranking percentile for this level.
  ranking_lower_bound: Decimal,
}

/// Auto-deleveraging queue thresholds for both short and long positions.
///
/// Always present inside [`MarketStats`] on live Extended responses.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DeleverageLevels {
  /// ADL thresholds for short positions.
  #[view(get(const = false))]
  short_positions: ThinVec<DeleverageLevel>,
  /// ADL thresholds for long positions.
  #[view(get(const = false))]
  long_positions: ThinVec<DeleverageLevel>,
}

/// Market-wide ticker, funding, open interest, and ADL statistics (`GET /api/v1/info/markets/{market}/stats`
/// and embedded on [`Market`]).
///
/// Note that `next_funding_rate` is encoded in Unix **milliseconds** (`TimestampMs`) on active
/// perpetuals and `0` on spot or delisted markets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketStats {
  /// 24-hour trading volume in collateral (USD).
  daily_volume: Decimal,
  /// 24-hour trading volume in base asset units.
  daily_volume_base: Decimal,
  /// 24-hour absolute price change (always present on live responses).
  daily_price_change: Decimal,
  /// 24-hour relative price change fraction.
  daily_price_change_percentage: Decimal,
  /// 24-hour lowest traded price.
  daily_low: Decimal,
  /// 24-hour highest traded price.
  daily_high: Decimal,
  /// Most recent trade price.
  last_price: Decimal,
  /// Current best ask price.
  ask_price: Decimal,
  /// Current best bid price.
  bid_price: Decimal,
  /// Current mark price.
  mark_price: Decimal,
  /// Current index / oracle price.
  index_price: Decimal,
  /// Current hourly funding rate.
  funding_rate: Decimal,
  /// Next funding settlement timestamp in Unix milliseconds (`0` on spot/delisted markets).
  next_funding_rate: TimestampMs,
  /// Current open interest in USD.
  open_interest: Decimal,
  /// Current open interest in base asset units.
  open_interest_base: Decimal,
  /// ADL ranking level thresholds for short and long positions.
  deleverage_levels: DeleverageLevels,
}

/// Bulk market stats row returned by `GET /api/v1/info/markets/stats`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketStatsRow {
  /// Market symbol.
  market: MarketName,
  /// Market statistics snapshot (wire key `"stats"`, accepting legacy alias `"marketStats"`).
  #[cfg_attr(feature = "serde", serde(rename = "stats", alias = "marketStats"))]
  market_stats: MarketStats,
}

/// Risk-factor margin tier inside [`TradingConfig`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RiskFactorTier {
  /// Position notional upper bound for this tier.
  upper_bound: Decimal,
  /// Initial margin risk factor (inverse of tier max leverage).
  risk_factor: Decimal,
  /// Whether this tier is available to standard user accounts (present on live mainnet responses).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_available_for_users: Option<bool>,
}

/// Order sizing, price increment, leverage, and risk-tier rules for a [`Market`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TradingConfig {
  /// Minimum allowed order quantity in base units.
  min_order_size: Decimal,
  /// Quantity step increment.
  min_order_size_change: Decimal,
  /// Price tick increment.
  min_price_change: Decimal,
  /// Maximum notional value of a single market order.
  max_market_order_value: Decimal,
  /// Maximum notional value of a single limit order.
  max_limit_order_value: Decimal,
  /// Maximum aggregate position notional value.
  max_position_value: Decimal,
  /// Maximum allowed leverage (`"1"` for spot markets).
  max_leverage: Decimal,
  /// Maximum concurrent open orders allowed on this market (accepts string or integer on wire).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u32_str_or_num"))]
  max_num_orders: u32,
  /// Upper relative cap on limit order prices.
  limit_price_cap: Decimal,
  /// Lower relative floor on limit order prices.
  limit_price_floor: Decimal,
  /// Risk-factor margin tiers ordered by ascending `upper_bound`.
  #[view(get(const = false))]
  risk_factor_config: ThinVec<RiskFactorTier>,
  /// Optional maximum funding rate bound.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_funding_rate: Option<Decimal>,
  /// Optional minimum funding rate bound.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  min_funding_rate: Option<Decimal>,
  /// Optional baseline funding interest rate component.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_interest_rate: Option<Decimal>,
  /// Optional per-market open order limit override.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u32_str_or_num"
    )
  )]
  max_num_orders_per_market: Option<u32>,
  /// Optional price band factor.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price_band_factor: Option<Decimal>,
  /// Optional explicit tick size.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tick_size: Option<Decimal>,
  /// Optional hourly funding rate cap.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  hourly_funding_rate_cap: Option<Decimal>,
  /// Optional market-wide open interest limit.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_interest_limit: Option<Decimal>,
  /// Optional post-withdrawal margin factor.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  post_withdrawal_margin_factor: Option<Decimal>,
  /// Whether unrealised PnL is withdrawable on this market (`uPnlWithdrawable`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "uPnlWithdrawable",
      default,
      skip_serializing_if = "Option::is_none"
    )
  )]
  u_pnl_withdrawable: Option<bool>,
}

/// Starknet / Arc L2 settlement asset IDs and fixed-point scaling resolutions for a [`Market`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct L2Config {
  /// L2 settlement engine type (for example, `"STARKX"`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  config_type: Utf8Bytes,
  /// Stark felt identifier of the collateral asset.
  collateral_id: StarkFeltHex,
  /// Fixed-point scaling factor for collateral quantities (for example, `1_000_000`).
  collateral_resolution: u64,
  /// Stark felt identifier of the synthetic / base asset.
  synthetic_id: StarkFeltHex,
  /// Fixed-point scaling factor for synthetic / base quantities.
  synthetic_resolution: u64,
}

/// Perpetual or spot market specification returned by `GET /api/v1/info/markets`.
///
/// Always branch on [`Market::market_type`] (`PERPETUAL` vs. `SPOT`), [`Market::is_rfq`],
/// [`Market::trading_hours`], and [`Market::is_off_hours`] rather than inferring behavior from
/// symbol suffixes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Market {
  /// Canonical market symbol (for example, `BTC-USD` or `BTCSPOT-USD`).
  name: MarketName,
  /// Optional display name shown in Extended UIs.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ui_name: Option<Utf8Bytes>,
  /// Market category (for example, `"Crypto"`, `"TradFi"`, `"FX"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  category: Option<Utf8Bytes>,
  /// Optional market sub-category (for example, `"DeFi"`, `"L1"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sub_category: Option<Utf8Bytes>,
  /// Optional human-readable market description (for example, `"Bitcoin"` or `"Aave"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  description: Option<Utf8Bytes>,
  /// Base / synthetic asset symbol.
  asset_name: AssetName,
  /// Display decimal precision of the base asset.
  asset_precision: u32,
  /// Quote / collateral asset symbol (typically `"USD"`).
  collateral_asset_name: AssetName,
  /// Display decimal precision of the collateral asset.
  collateral_asset_precision: u32,
  /// Whether the market is currently active.
  active: bool,
  /// Detailed market lifecycle status.
  status: MarketStatus,
  /// Instrument class (`PERPETUAL` vs. `SPOT`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  market_type: MarketType,
  /// Embedded market statistics snapshot.
  market_stats: MarketStats,
  /// Order sizing, price tick, leverage, and margin tier configuration.
  trading_config: TradingConfig,
  /// Starknet / Arc L2 settlement identifiers and resolutions.
  l2_config: L2Config,
  /// Whether the market is visible on Extended's web interface.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  visible_on_ui: Option<bool>,
  /// Listing creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  created_at: Option<TimestampMs>,
  /// Scheduled trading open timestamp in Unix milliseconds for prelisted / recently launched markets.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tradable_from: Option<TimestampMs>,
  /// Whether orders for this market MUST route to `POST /api/v1/user/order/rfq` instead of `/user/order`.
  #[cfg_attr(feature = "serde", serde(default))]
  is_rfq: bool,
  /// Trading schedule classification (`CONTINUOUS`, `WEEKDAYS`, `NO_OVERNIGHT`, `REGULAR`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trading_hours: Option<TradingHours>,
  /// Whether the market is currently outside regular trading hours.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_off_hours: Option<bool>,
  /// Reference calendar identifier (literal `"null"` on wire maps to `Some(ReferenceMarket::None)`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reference_market: Option<ReferenceMarket>,
}

impl Market {
  /// Returns `true` if `market_type` is [`MarketType::Perpetual`].
  #[inline]
  pub const fn is_perpetual(&self) -> bool {
    self.market_type.is_perpetual()
  }

  /// Returns `true` if `market_type` is [`MarketType::Spot`].
  #[inline]
  pub const fn is_spot(&self) -> bool {
    self.market_type.is_spot()
  }
}

/// Asset specification returned by `GET /api/v1/info/assets`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Asset {
  /// Numeric asset identifier.
  id: AssetId,
  /// Asset symbol name (for example, `USD`, `BTCSPOT`, `XVS`).
  name: AssetName,
  /// Optional canonical wire symbol string (`symbol`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Utf8Bytes>,
  /// Optional human-readable asset description.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  description: Option<Utf8Bytes>,
  /// Optional display name shown in Extended UIs (`uiName`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ui_name: Option<Utf8Bytes>,
  /// Display decimal precision.
  precision: u32,
  /// Whether the asset is active (wire key `"isActive"`, accepting legacy alias `"active"`).
  #[cfg_attr(feature = "serde", serde(rename = "isActive", alias = "active"))]
  active: bool,
  /// Whether the asset is a primary collateral asset.
  is_collateral: bool,
  /// Whether the asset can be posted as multi-collateral (`canBeUsedAsCollateral`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  can_be_used_as_collateral: Option<bool>,
  /// L2 Stark settlement identifier (wire key `"starkexId"`, accepting `"settlementExternalId"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "starkexId", alias = "settlementExternalId")
  )]
  settlement_external_id: StarkFeltHex,
  /// Fixed-point L2 settlement resolution (wire key `"starkexResolution"`, accepting `"settlementResolution"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "starkexResolution", alias = "settlementResolution")
  )]
  settlement_resolution: u64,
  /// L1 external identifier (empty string `""` on pure perpetual synthetic assets).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "l1Id", default))]
  l1_id: Utf8Bytes,
  /// Optional L1 token scaling resolution.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l1_resolution: Option<u64>,
  /// Optional asset metadata version counter.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  version: Option<u32>,
  /// Optional asset class (`PERPETUAL` or `SPOT`, wire key `"type"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "type", default, skip_serializing_if = "Option::is_none")
  )]
  asset_type: Option<MarketType>,
  /// On-chain 20-byte EVM contract address on Arc (present on Arc-settled spot/collateral assets).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  arc_address: Option<EvmAddress>,
  /// Asset creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  created_at: Option<TimestampMs>,
  /// Whether this asset is backed by spot holdings.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_spot: Option<bool>,
  /// Whether this asset represents an XVS liquidity vault share token (`isVaultShare`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_vault_share: Option<bool>,
  /// Optional collateral contribution haircut factor.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  collateral_factor: Option<Decimal>,
  /// Collateral risk-factor haircut tiers (`riskFactors`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  risk_factors: ThinVec<RiskFactorTier>,
  /// Available-for-trade haircut tiers (`availableForTradeFactors`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  available_for_trade_factors: ThinVec<RiskFactorTier>,
}

/// Single price level inside a REST [`OrderBookSnapshot`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBookLevel {
  /// Resting quantity at this price level.
  qty: Decimal,
  /// Price of this level.
  price: Decimal,
}

/// REST order book snapshot returned by `GET /api/v1/info/markets/{market}/orderbook`.
///
/// For RFQ markets this endpoint returns the indicative book only; the real resting RFQ book is
/// exposed exclusively over WebSocket (`/orderbooks/rfq/{market}` or WS v2 `rfqOnly: true`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBookSnapshot {
  /// Market symbol.
  market: MarketName,
  /// Bid levels ordered best (highest) first.
  #[view(get(const = false))]
  bid: ThinVec<OrderBookLevel>,
  /// Ask levels ordered best (lowest) first.
  #[view(get(const = false))]
  ask: ThinVec<OrderBookLevel>,
}

impl OrderBookSnapshot {
  /// Returns the best (highest-priced) bid level, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<&OrderBookLevel> {
    self.bid.first()
  }

  /// Returns the best (lowest-priced) ask level, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<&OrderBookLevel> {
    self.ask.first()
  }
}

/// Public executed trade returned by `GET /api/v1/info/markets/{market}/trades` and WS trade streams.
///
/// Uses Extended's compact single- and two-letter wire keys (`i`, `m`, `S`, `tT`, `T`, `p`, `q`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PublicTrade {
  /// Trade identifier (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  id: TradeId,
  /// Market symbol (wire key `"m"`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  market: MarketName,
  /// Aggressor side (wire key `"S"`).
  #[cfg_attr(feature = "serde", serde(rename = "S"))]
  side: Side,
  /// Trade execution type (wire key `"tT"`).
  #[cfg_attr(feature = "serde", serde(rename = "tT"))]
  trade_type: TradeType,
  /// Execution timestamp in Unix milliseconds (wire key `"T"`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  timestamp: TimestampMs,
  /// Execution price (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Executed base quantity (wire key `"q"`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  qty: Decimal,
}

/// OHLC(V) candlestick bar returned by `GET /api/v1/info/candles/{market}/{candleType}` and WS
/// candle streams.
///
/// `trades` candles populate `volume` (`"v"`), whereas `mark-prices` and `index-prices` candles
/// omit `"v"` completely.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Candle {
  /// Opening price (wire key `"o"`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  open: Decimal,
  /// Lowest price (wire key `"l"`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  low: Decimal,
  /// Highest price (wire key `"h"`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  high: Decimal,
  /// Closing price (wire key `"c"`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  close: Decimal,
  /// Traded base volume (wire key `"v"`; omitted on `mark-prices` and `index-prices` candles).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "v", default, skip_serializing_if = "Option::is_none")
  )]
  volume: Option<Decimal>,
  /// Candle open timestamp in Unix milliseconds (wire key `"T"`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  timestamp: TimestampMs,
}

/// Historical or streaming funding rate data point (`GET /api/v1/info/{market}/funding` and WS `funding`).
///
/// Uses compact wire keys (`m`, `f`, `T`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRatePoint {
  /// Market symbol (wire key `"m"`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  market: MarketName,
  /// Funding rate applied at `timestamp` (wire key `"f"`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  funding_rate: Decimal,
  /// Settlement timestamp in Unix milliseconds (wire key `"T"`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  timestamp: TimestampMs,
}

/// Historical open interest observation (`GET /api/v1/info/{market}/open-interests`).
///
/// Uses compact wire keys (`i` = USD open interest, `I` = base open interest, `t` = Unix ms).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenInterestPoint {
  /// Open interest denominated in USD (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  open_interest_usd: Decimal,
  /// Open interest denominated in base asset units (wire key `"I"`).
  #[cfg_attr(feature = "serde", serde(rename = "I"))]
  open_interest_base: Decimal,
  /// Observation timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
}

/// Exchange health status returned by `GET /api/v1/info/status`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SystemStatus {
  /// Exchange operational status string (wire key `"operationalStatus"`, e.g.
  /// `"FULLY_OPERATIONAL"`, accepting legacy alias `"status"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "operationalStatus", alias = "status")
  )]
  status: Utf8Bytes,
  /// Optional server timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timestamp: Option<TimestampMs>,
}

/// Global exchange settings returned by `GET /api/v1/info/settings`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ExchangeSettings {
  /// Starknet settlement contract address (`starknetContractAddress`), if exposed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  starknet_contract_address: Option<StarkFeltHex>,
  /// Legacy StarkEx contract address (`starkExContractAddress`), if exposed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stark_ex_contract_address: Option<StarkFeltHex>,
  /// Collateral asset Stark felt identifier, if exposed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  collateral_asset_id: Option<StarkFeltHex>,
  /// Default maker fee rate.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  default_maker_fee_rate: Option<Decimal>,
  /// Default taker fee rate.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  default_taker_fee_rate: Option<Decimal>,
  /// Global maximum allowed builder fee rate.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_builder_fee_rate: Option<Decimal>,
}

/// Starknet / SNIP-12 signing domain and contract metadata returned by `GET /api/v1/info/starknet`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StarknetConfig {
  /// SNIP-12 domain name (`"Perpetuals"`).
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// SNIP-12 domain version (`"v0"`).
  #[view(get(const = false))]
  version: Utf8Bytes,
  /// SNIP-12 chain identifier (`"SN_MAIN"` or `"SN_SEPOLIA"`).
  #[view(get(const = false))]
  chain_id: Utf8Bytes,
  /// SNIP-12 revision (`1`).
  revision: u32,
  /// Optional settlement contract address.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  contract_address: Option<StarkFeltHex>,
  /// Optional collateral asset Stark felt identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  collateral_asset_id: Option<StarkFeltHex>,
}

/// Optional APR component breakdown inside [`VaultSummary`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultAprBreakdown {
  /// Base vault APR fraction (`baseApr`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base_apr: Option<Decimal>,
  /// Maximum bonus / extra APR fraction (`maxExtraApr`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_extra_apr: Option<Decimal>,
  /// APR attributable to trading PnL.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trading_apr: Option<Decimal>,
  /// APR attributable to funding payments.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_apr: Option<Decimal>,
  /// APR attributable to fee sharing / rebates.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fees_apr: Option<Decimal>,
  /// Aggregate APR.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_apr: Option<Decimal>,
}

/// Public XVS liquidity vault summary returned by `GET /api/v1/vault/public/summary`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultSummary {
  /// Total vault equity in USD.
  equity: Decimal,
  /// Vault wallet balance in USD.
  wallet_balance: Decimal,
  /// Annualized percentage return over the last 30 days.
  #[cfg_attr(feature = "serde", serde(rename = "last30dApr"))]
  last_30d_apr: Decimal,
  /// Annualized percentage return over the prior calendar month.
  last_month_apr: Decimal,
  /// Current net notional exposure.
  exposure: Decimal,
  /// Number of active depositors.
  number_of_depositors: u64,
  /// Vault age in days.
  age_days: u64,
  /// Vault operator profit share fraction.
  profit_share: Decimal,
  /// Optional component breakdown of vault APR.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  apr_breakdown: Option<VaultAprBreakdown>,
}

/// Aggregated XVS liquidity vault performance summary returned by
/// `GET /api/v1/vault/public/performance?interval=WEEK|MONTH|YEAR|ALL`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultPerformance {
  /// Cumulative vault PnL over the requested interval.
  total_pnl: Decimal,
  /// Annualized percentage return over the requested interval.
  apr_percentage: Decimal,
  /// Maximum drawdown observed over the requested interval.
  max_drawdown: Decimal,
  /// Gross profit divided by gross loss over the requested interval.
  profit_factor: Decimal,
  /// Fraction of profitable periods/trades over the requested interval.
  win_rate: Decimal,
  /// Total trading volume over the requested interval.
  trading_volume: Decimal,
  /// Sharpe ratio over the requested interval.
  sharpe_ratio: Decimal,
  /// Optional component breakdown of vault APR.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  apr_breakdown: Option<VaultAprBreakdown>,
}

/// Historical data point inside time-series vault performance records.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultPerformancePoint {
  /// Snapshot timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Vault equity at `timestamp`.
  equity: Decimal,
  /// Optional cumulative or period PnL.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pnl: Option<Decimal>,
  /// Optional annualized return at `timestamp`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  apr: Option<Decimal>,
}

/// Kinked utilization-to-rate curve parameters returned by Extended's interest rate endpoints.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InterestRateCurveParams {
  /// Current pool utilization ratio (`0..=1`).
  current_utilization: Decimal,
  /// Current annualized interest rate.
  current_rate: Decimal,
  /// Kink / target utilization ratio.
  target_utilization: Decimal,
  /// Minimum base interest rate at zero utilization.
  min_rate: Decimal,
  /// Target interest rate at `target_utilization`.
  target_rate: Decimal,
  /// Maximum interest rate at full utilization.
  max_rate: Decimal,
}

/// Per-asset interest rate curve entry inside [`InterestRateCurveItem`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AssetInterestRateCurve {
  /// Numeric Extended asset identifier (`assetId`).
  asset_id: AssetId,
  /// Kinked utilization-to-rate curve parameters for this asset.
  curve: InterestRateCurveParams,
  /// Effective calculated borrow/interest rate for this asset.
  calculated_rate: Decimal,
  /// Total amount borrowed for this asset.
  amount_borrowed: Decimal,
}

/// Timestamped global and per-asset money-market interest rate curve snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InterestRateCurveItem {
  /// Snapshot timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Aggregate USD amount borrowed across the global pool.
  amount_borrowed: Decimal,
  /// Global utilization-to-rate curve parameters.
  global_curve: InterestRateCurveParams,
  /// Per-asset curve entries (`assetCurves`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  asset_curves: ThinVec<AssetInterestRateCurve>,
}

/// Response payload for `GET /api/v1/interest/info/rate-curves?interval=DAY|WEEK|MONTH|YEAR|ALL`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InterestRateCurvesResponse {
  /// Historical global and per-asset interest rate curve snapshots (`items`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  items: ThinVec<InterestRateCurveItem>,
}

/// Response payload for `GET /api/v1/interest/info/latest-rate-curves`.
///
/// Extended returns `{}` (`item == None`) when no interest rate curve snapshot is active (for
/// example, on Testnet).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LatestInterestRateCurveResponse {
  /// Latest global and per-asset interest rate curve snapshot, if available.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  item: Option<InterestRateCurveItem>,
}

/// Single utilization-to-rate coordinate on an Extended money market interest rate curve.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InterestRateCurvePoint {
  /// Pool utilization ratio (`0..=1`).
  utilization: Decimal,
  /// Annualized borrow interest rate at this utilization point.
  borrow_rate: Decimal,
  /// Annualized supply interest rate at this utilization point.
  supply_rate: Decimal,
}

/// Interest rate curve snapshot returned by `GET /api/v1/interest/info/{rate-curves,latest-rate-curves}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InterestRateSnapshot {
  /// Asset symbol for this money market rate curve.
  asset: AssetName,
  /// Snapshot timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Curve points ordered by ascending utilization.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  points: ThinVec<InterestRateCurvePoint>,
  /// Current pool utilization ratio, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  utilization: Option<Decimal>,
  /// Current annualized borrow rate, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  borrow_rate: Option<Decimal>,
  /// Current annualized supply rate, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  supply_rate: Option<Decimal>,
}
