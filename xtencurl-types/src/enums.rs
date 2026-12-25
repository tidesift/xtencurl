//! Closed and open protocol enumerations for Extended REST and WebSocket APIs.

use core::time::Duration;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::error::ParseEnumError;

/// Top-level status discriminator on uniform Extended REST envelopes and WS v2 RPC ACKs.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ApiStatus {
  /// Request succeeded (`"OK"`).
  #[view(str = "OK")]
  #[cfg_attr(feature = "serde", serde(rename = "OK"))]
  Ok,
  /// Request failed (`"ERROR"`).
  #[view(str = "ERROR")]
  #[cfg_attr(feature = "serde", serde(rename = "ERROR"))]
  Error,
}

impl ApiStatus {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "OK" => Ok(Self::Ok),
      "ERROR" => Ok(Self::Error),
      _ => Err(ParseEnumError::new("ApiStatus")),
    }
  }
}

closed_str_enum_impls!(ApiStatus, ParseEnumError);

/// Order or trade direction (`"BUY"` or `"SELL"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Side {
  /// Buy / bid side (`"BUY"`).
  #[view(str = "BUY")]
  #[cfg_attr(feature = "serde", serde(rename = "BUY"))]
  Buy,
  /// Sell / ask side (`"SELL"`).
  #[view(str = "SELL")]
  #[cfg_attr(feature = "serde", serde(rename = "SELL"))]
  Sell,
}

impl Side {
  /// Returns the opposite side (`Buy` <-> `Sell`).
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Buy => Self::Sell,
      Self::Sell => Self::Buy,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "BUY" => Ok(Self::Buy),
      "SELL" => Ok(Self::Sell),
      _ => Err(ParseEnumError::new("Side")),
    }
  }
}

closed_str_enum_impls!(Side, ParseEnumError);

/// Perpetual position direction (`"LONG"` or `"SHORT"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PositionSide {
  /// Long perpetual position (`"LONG"`).
  #[view(str = "LONG")]
  #[cfg_attr(feature = "serde", serde(rename = "LONG"))]
  Long,
  /// Short perpetual position (`"SHORT"`).
  #[view(str = "SHORT")]
  #[cfg_attr(feature = "serde", serde(rename = "SHORT"))]
  Short,
}

impl PositionSide {
  /// Returns the opposite position side (`Long` <-> `Short`).
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Long => Self::Short,
      Self::Short => Self::Long,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "LONG" => Ok(Self::Long),
      "SHORT" => Ok(Self::Short),
      _ => Err(ParseEnumError::new("PositionSide")),
    }
  }
}

closed_str_enum_impls!(PositionSide, ParseEnumError);

/// Order time-in-force policy (`"GTT"`, `"IOC"`, `"TOB"`, or deprecated `"FOK"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TimeInForce {
  /// Good-til-time (`"GTT"`).
  #[view(str = "GTT")]
  #[cfg_attr(feature = "serde", serde(rename = "GTT"))]
  Gtt,
  /// Immediate-or-cancel (`"IOC"`).
  #[view(str = "IOC")]
  #[cfg_attr(feature = "serde", serde(rename = "IOC"))]
  Ioc,
  /// Top-of-book (`"TOB"` — must be limit post-only; else error `1157`).
  #[view(str = "TOB")]
  #[cfg_attr(feature = "serde", serde(rename = "TOB"))]
  Tob,
  /// Fill-or-kill (`"FOK"` — deprecated on Extended).
  #[view(str = "FOK")]
  #[cfg_attr(feature = "serde", serde(rename = "FOK"))]
  Fok,
}

impl TimeInForce {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "GTT" => Ok(Self::Gtt),
      "IOC" => Ok(Self::Ioc),
      "TOB" => Ok(Self::Tob),
      "FOK" => Ok(Self::Fok),
      _ => Err(ParseEnumError::new("TimeInForce")),
    }
  }
}

closed_str_enum_impls!(TimeInForce, ParseEnumError);

/// Self-trade protection scope (`"DISABLED"`, `"ACCOUNT"`, or `"CLIENT"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum SelfTradeProtectionLevel {
  /// Self-trade protection disabled (`"DISABLED"`).
  #[view(str = "DISABLED")]
  #[cfg_attr(feature = "serde", serde(rename = "DISABLED"))]
  Disabled,
  /// Prevent self-trades within the same sub-account (`"ACCOUNT"`).
  #[view(str = "ACCOUNT")]
  #[cfg_attr(feature = "serde", serde(rename = "ACCOUNT"))]
  Account,
  /// Prevent self-trades across all sub-accounts of the same client (`"CLIENT"`).
  #[view(str = "CLIENT")]
  #[cfg_attr(feature = "serde", serde(rename = "CLIENT"))]
  Client,
}

impl SelfTradeProtectionLevel {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "DISABLED" => Ok(Self::Disabled),
      "ACCOUNT" => Ok(Self::Account),
      "CLIENT" => Ok(Self::Client),
      _ => Err(ParseEnumError::new("SelfTradeProtectionLevel")),
    }
  }
}

closed_str_enum_impls!(SelfTradeProtectionLevel, ParseEnumError);

/// Take-profit / stop-loss attachment scope (`"ORDER"` or `"POSITION"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderTpslType {
  /// Attached to an individual order's filled quantity (`"ORDER"`).
  #[view(str = "ORDER")]
  #[cfg_attr(feature = "serde", serde(rename = "ORDER"))]
  Order,
  /// Applies to the entire perpetual position (`"POSITION"`).
  #[view(str = "POSITION")]
  #[cfg_attr(feature = "serde", serde(rename = "POSITION"))]
  Position,
}

impl OrderTpslType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ORDER" => Ok(Self::Order),
      "POSITION" => Ok(Self::Position),
      _ => Err(ParseEnumError::new("OrderTpslType")),
    }
  }
}

closed_str_enum_impls!(OrderTpslType, ParseEnumError);

/// Conditional trigger crossing direction (`"UP"` or `"DOWN"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TriggerDirection {
  /// Triggers when the reference price rises to or above the trigger price (`"UP"`).
  #[view(str = "UP")]
  #[cfg_attr(feature = "serde", serde(rename = "UP"))]
  Up,
  /// Triggers when the reference price falls to or below the trigger price (`"DOWN"`).
  #[view(str = "DOWN")]
  #[cfg_attr(feature = "serde", serde(rename = "DOWN"))]
  Down,
}

impl TriggerDirection {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "UP" => Ok(Self::Up),
      "DOWN" => Ok(Self::Down),
      _ => Err(ParseEnumError::new("TriggerDirection")),
    }
  }
}

closed_str_enum_impls!(TriggerDirection, ParseEnumError);

/// Execution price mode for triggered conditional or TP/SL orders (`"MARKET"` or `"LIMIT"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderPriceType {
  /// Execute at market price on trigger (`"MARKET"`).
  #[view(str = "MARKET")]
  #[cfg_attr(feature = "serde", serde(rename = "MARKET"))]
  Market,
  /// Execute at the specified limit price on trigger (`"LIMIT"`).
  #[view(str = "LIMIT")]
  #[cfg_attr(feature = "serde", serde(rename = "LIMIT"))]
  Limit,
}

impl OrderPriceType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "MARKET" => Ok(Self::Market),
      "LIMIT" => Ok(Self::Limit),
      _ => Err(ParseEnumError::new("OrderPriceType")),
    }
  }
}

closed_str_enum_impls!(OrderPriceType, ParseEnumError);

/// Sort key accepted by `GET /api/v1/user/orders/history` (`"ID"` or `"UPDATED_AT"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderSortBy {
  /// Sort descending by order ID (`"ID"`).
  #[view(str = "ID")]
  #[cfg_attr(feature = "serde", serde(rename = "ID"))]
  Id,
  /// Sort descending by last updated timestamp (`"UPDATED_AT"`).
  #[view(str = "UPDATED_AT")]
  #[cfg_attr(feature = "serde", serde(rename = "UPDATED_AT"))]
  UpdatedAt,
}

impl OrderSortBy {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ID" => Ok(Self::Id),
      "UPDATED_AT" => Ok(Self::UpdatedAt),
      _ => Err(ParseEnumError::new("OrderSortBy")),
    }
  }
}

closed_str_enum_impls!(OrderSortBy, ParseEnumError);

/// Candle price series path parameter for REST `/api/v1/info/candles/{market}/{candleType}` and
/// WS v1 `/candles/{market}/{candleType}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum CandleType {
  /// Executed trade candles (`"trades"`; includes volume `v`).
  #[view(str = "trades")]
  #[cfg_attr(feature = "serde", serde(rename = "trades"))]
  Trades,
  /// Mark-price candles (`"mark-prices"`; omits volume `v`).
  #[view(str = "mark-prices")]
  #[cfg_attr(feature = "serde", serde(rename = "mark-prices"))]
  MarkPrices,
  /// Index-price candles (`"index-prices"`; omits volume `v`).
  #[view(str = "index-prices")]
  #[cfg_attr(feature = "serde", serde(rename = "index-prices"))]
  IndexPrices,
}

impl CandleType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "trades" => Ok(Self::Trades),
      "mark-prices" => Ok(Self::MarkPrices),
      "index-prices" => Ok(Self::IndexPrices),
      _ => Err(ParseEnumError::new("CandleType")),
    }
  }
}

closed_str_enum_impls!(CandleType, ParseEnumError);

/// Closed interval enum for `GET /api/v1/info/{market}/open-interests`.
///
/// Only ISO-8601 `"PT1H"` and `"P1D"` are valid on Extended; `"P1H"` triggers HTTP 500 `code: 1006`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OpenInterestInterval {
  /// 1-hour open interest series (`"PT1H"`).
  #[view(str = "PT1H")]
  #[cfg_attr(feature = "serde", serde(rename = "PT1H"))]
  Pt1h,
  /// 1-day open interest series (`"P1D"`).
  #[view(str = "P1D")]
  #[cfg_attr(feature = "serde", serde(rename = "P1D"))]
  P1d,
}

impl OpenInterestInterval {
  /// Returns the fixed [`Duration`] of this open interest bucket.
  #[inline]
  pub const fn as_duration(self) -> Duration {
    match self {
      Self::Pt1h => Duration::from_secs(60 * 60),
      Self::P1d => Duration::from_secs(24 * 60 * 60),
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "PT1H" => Ok(Self::Pt1h),
      "P1D" => Ok(Self::P1d),
      _ => Err(ParseEnumError::new("OpenInterestInterval")),
    }
  }
}

closed_str_enum_impls!(OpenInterestInterval, ParseEnumError);

/// ISO-8601 candlestick interval accepted by Extended REST and WebSocket candle endpoints.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum CandleInterval {
  /// 1-minute bar (`"PT1M"`).
  #[view(str = "PT1M")]
  #[cfg_attr(feature = "serde", serde(rename = "PT1M"))]
  Pt1m,
  /// 5-minute bar (`"PT5M"`).
  #[view(str = "PT5M")]
  #[cfg_attr(feature = "serde", serde(rename = "PT5M"))]
  Pt5m,
  /// 15-minute bar (`"PT15M"`).
  #[view(str = "PT15M")]
  #[cfg_attr(feature = "serde", serde(rename = "PT15M"))]
  Pt15m,
  /// 30-minute bar (`"PT30M"`).
  #[view(str = "PT30M")]
  #[cfg_attr(feature = "serde", serde(rename = "PT30M"))]
  Pt30m,
  /// 1-hour bar (`"PT1H"`).
  #[view(str = "PT1H")]
  #[cfg_attr(feature = "serde", serde(rename = "PT1H"))]
  Pt1h,
  /// 2-hour bar (`"PT2H"`).
  #[view(str = "PT2H")]
  #[cfg_attr(feature = "serde", serde(rename = "PT2H"))]
  Pt2h,
  /// 4-hour bar (`"PT4H"`).
  #[view(str = "PT4H")]
  #[cfg_attr(feature = "serde", serde(rename = "PT4H"))]
  Pt4h,
  /// 8-hour bar (`"PT8H"`).
  #[view(str = "PT8H")]
  #[cfg_attr(feature = "serde", serde(rename = "PT8H"))]
  Pt8h,
  /// 12-hour bar (`"PT12H"`).
  #[view(str = "PT12H")]
  #[cfg_attr(feature = "serde", serde(rename = "PT12H"))]
  Pt12h,
  /// 1-day bar (`"P1D"`).
  #[view(str = "P1D")]
  #[cfg_attr(feature = "serde", serde(rename = "P1D"))]
  P1d,
  /// 7-day bar (`"P7D"`).
  #[view(str = "P7D")]
  #[cfg_attr(feature = "serde", serde(rename = "P7D"))]
  P7d,
  /// 30-day bar (`"P30D"`).
  #[view(str = "P30D")]
  #[cfg_attr(feature = "serde", serde(rename = "P30D"))]
  P30d,
}

impl CandleInterval {
  /// Returns the fixed [`Duration`] represented by this interval.
  #[inline]
  pub const fn as_duration(self) -> Duration {
    let secs = match self {
      Self::Pt1m => 60,
      Self::Pt5m => 5 * 60,
      Self::Pt15m => 15 * 60,
      Self::Pt30m => 30 * 60,
      Self::Pt1h => 60 * 60,
      Self::Pt2h => 2 * 60 * 60,
      Self::Pt4h => 4 * 60 * 60,
      Self::Pt8h => 8 * 60 * 60,
      Self::Pt12h => 12 * 60 * 60,
      Self::P1d => 24 * 60 * 60,
      Self::P7d => 7 * 24 * 60 * 60,
      Self::P30d => 30 * 24 * 60 * 60,
    };
    Duration::from_secs(secs)
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "PT1M" => Ok(Self::Pt1m),
      "PT5M" => Ok(Self::Pt5m),
      "PT15M" => Ok(Self::Pt15m),
      "PT30M" => Ok(Self::Pt30m),
      "PT1H" => Ok(Self::Pt1h),
      "PT2H" => Ok(Self::Pt2h),
      "PT4H" => Ok(Self::Pt4h),
      "PT8H" => Ok(Self::Pt8h),
      "PT12H" => Ok(Self::Pt12h),
      "P1D" => Ok(Self::P1d),
      "P7D" => Ok(Self::P7d),
      "P30D" => Ok(Self::P30d),
      _ => Err(ParseEnumError::new("CandleInterval")),
    }
  }
}

closed_str_enum_impls!(CandleInterval, ParseEnumError);

/// Order book depth selector on WS v2 `/v2/rpc` `orderbooks` subscriptions (`"full"` or `"1"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsV2BookDepth {
  /// Full L2 order book with 100 ms deltas and 60 s snapshots (`"full"`).
  #[view(str = "full")]
  #[cfg_attr(feature = "serde", serde(rename = "full"))]
  Full,
  /// Top-of-book (BBO) 10 ms snapshots (`"1"`).
  #[view(str = "1")]
  #[cfg_attr(feature = "serde", serde(rename = "1"))]
  Top,
}

impl WsV2BookDepth {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "full" => Ok(Self::Full),
      "1" => Ok(Self::Top),
      _ => Err(ParseEnumError::new("WsV2BookDepth")),
    }
  }
}

closed_str_enum_impls!(WsV2BookDepth, ParseEnumError);

/// Price stream type selector on WS v2 `/v2/rpc` `prices` subscriptions (`"mark"` or `"index"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsV2PriceType {
  /// Mark price feed (`"mark"`).
  #[view(str = "mark")]
  #[cfg_attr(feature = "serde", serde(rename = "mark"))]
  Mark,
  /// Index price feed (`"index"`).
  #[view(str = "index")]
  #[cfg_attr(feature = "serde", serde(rename = "index"))]
  Index,
}

impl WsV2PriceType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "mark" => Ok(Self::Mark),
      "index" => Ok(Self::Index),
      _ => Err(ParseEnumError::new("WsV2PriceType")),
    }
  }
}

closed_str_enum_impls!(WsV2PriceType, ParseEnumError);

/// Candle series selector on WS v2 `/v2/rpc` `candles` subscriptions (`"mark"`, `"index"`, or `"last"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsV2CandleType {
  /// Mark-price candles (`"mark"`).
  #[view(str = "mark")]
  #[cfg_attr(feature = "serde", serde(rename = "mark"))]
  Mark,
  /// Index-price candles (`"index"`).
  #[view(str = "index")]
  #[cfg_attr(feature = "serde", serde(rename = "index"))]
  Index,
  /// Last-trade candles (`"last"`).
  #[view(str = "last")]
  #[cfg_attr(feature = "serde", serde(rename = "last"))]
  Last,
}

impl WsV2CandleType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "mark" => Ok(Self::Mark),
      "index" => Ok(Self::Index),
      "last" => Ok(Self::Last),
      _ => Err(ParseEnumError::new("WsV2CandleType")),
    }
  }
}

closed_str_enum_impls!(WsV2CandleType, ParseEnumError);

/// JSON-RPC 2.0 method name for WS v2 `/stream.extended.exchange/v2/rpc`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsV2Method {
  /// Subscribe to a topic (`"subscribe"`).
  #[view(str = "subscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "subscribe"))]
  Subscribe,
  /// Unsubscribe from a topic (`"unsubscribe"`).
  #[view(str = "unsubscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "unsubscribe"))]
  Unsubscribe,
  /// Application-level JSON-RPC ping (`"ping"`).
  #[view(str = "ping")]
  #[cfg_attr(feature = "serde", serde(rename = "ping"))]
  Ping,
  /// List currently active subscriptions on the connection (`"list-subscriptions"`).
  #[view(str = "list-subscriptions")]
  #[cfg_attr(feature = "serde", serde(rename = "list-subscriptions"))]
  ListSubscriptions,
}

impl WsV2Method {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "subscribe" => Ok(Self::Subscribe),
      "unsubscribe" => Ok(Self::Unsubscribe),
      "ping" => Ok(Self::Ping),
      "list-subscriptions" => Ok(Self::ListSubscriptions),
      _ => Err(ParseEnumError::new("WsV2Method")),
    }
  }
}

closed_str_enum_impls!(WsV2Method, ParseEnumError);

/// Market instrument class (`"PERPETUAL"`, `"SPOT"`, or an unrecognized future value).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum MarketType {
  /// Perpetual futures contract (`"PERPETUAL"`).
  Perpetual,
  /// Spot market (`"SPOT"`).
  Spot,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl MarketType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Perpetual => "PERPETUAL",
      Self::Spot => "SPOT",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "PERPETUAL" => Some(Self::Perpetual),
      "SPOT" => Some(Self::Spot),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(MarketType, "a market type string");

/// Market lifecycle trading status.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum MarketStatus {
  /// Fully active for trading (`"ACTIVE"`).
  Active,
  /// Only position-reducing orders are accepted (`"REDUCE_ONLY"`).
  ReduceOnly,
  /// Permanently delisted (`"DELISTED"`).
  Delisted,
  /// Listed in advance of trading open (`"PRELISTED"`).
  Prelisted,
  /// Disabled (`"DISABLED"`).
  Disabled,
  /// Open interest capped to reduce-only (`"REDUCE_ONLY_OI"`).
  ReduceOnlyOi,
  /// Temporarily paused (`"PAUSED"`).
  Paused,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl MarketStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Active => "ACTIVE",
      Self::ReduceOnly => "REDUCE_ONLY",
      Self::Delisted => "DELISTED",
      Self::Prelisted => "PRELISTED",
      Self::Disabled => "DISABLED",
      Self::ReduceOnlyOi => "REDUCE_ONLY_OI",
      Self::Paused => "PAUSED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "ACTIVE" => Some(Self::Active),
      "REDUCE_ONLY" => Some(Self::ReduceOnly),
      "DELISTED" => Some(Self::Delisted),
      "PRELISTED" => Some(Self::Prelisted),
      "DISABLED" => Some(Self::Disabled),
      "REDUCE_ONLY_OI" => Some(Self::ReduceOnlyOi),
      "PAUSED" => Some(Self::Paused),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(MarketStatus, "a market status string");

/// Market trading schedule classification (`tradingHours`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TradingHours {
  /// 24/7 continuous trading (`"CONTINUOUS"`).
  Continuous,
  /// Weekday sessions (`"WEEKDAYS"`).
  Weekdays,
  /// Closed during overnight sessions (`"NO_OVERNIGHT"`).
  NoOvernight,
  /// Regular reference-exchange hours (`"REGULAR"`).
  Regular,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TradingHours {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Continuous => "CONTINUOUS",
      Self::Weekdays => "WEEKDAYS",
      Self::NoOvernight => "NO_OVERNIGHT",
      Self::Regular => "REGULAR",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "CONTINUOUS" => Some(Self::Continuous),
      "WEEKDAYS" => Some(Self::Weekdays),
      "NO_OVERNIGHT" => Some(Self::NoOvernight),
      "REGULAR" => Some(Self::Regular),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TradingHours, "a trading hours string");

/// Reference calendar identifier (`referenceMarket` on `GET /api/v1/info/markets`).
///
/// Extended encodes an unassigned reference market as the literal JSON string `"null"` (distinct
/// from JSON `null`), which maps explicitly to [`ReferenceMarket::None`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum ReferenceMarket {
  /// Literal wire string `"null"` when no reference calendar is assigned.
  None,
  /// 24/7 continuous crypto market (`"always_open"`).
  AlwaysOpen,
  /// CME commodities calendar (`"commodity_cme"`).
  CommodityCme,
  /// Foreign exchange calendar (`"fx"`).
  Fx,
  /// Japanese equities calendar (`"jp_equity"`).
  JpEquity,
  /// Korean equities calendar (`"kr_equity"`).
  KrEquity,
  /// US equities calendar (`"us_equity"`).
  UsEquity,
  /// US equity index futures calendar (`"us_index_fut"`).
  UsIndexFut,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ReferenceMarket {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::None => "null",
      Self::AlwaysOpen => "always_open",
      Self::CommodityCme => "commodity_cme",
      Self::Fx => "fx",
      Self::JpEquity => "jp_equity",
      Self::KrEquity => "kr_equity",
      Self::UsEquity => "us_equity",
      Self::UsIndexFut => "us_index_fut",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "null" => Some(Self::None),
      "always_open" => Some(Self::AlwaysOpen),
      "commodity_cme" => Some(Self::CommodityCme),
      "fx" => Some(Self::Fx),
      "jp_equity" => Some(Self::JpEquity),
      "kr_equity" => Some(Self::KrEquity),
      "us_equity" => Some(Self::UsEquity),
      "us_index_fut" => Some(Self::UsIndexFut),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(ReferenceMarket, "a reference market string");

/// Order execution type (`"LIMIT"`, `"MARKET"`, `"CONDITIONAL"`, `"TPSL"`, `"TWAP"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderType {
  /// Limit order (`"LIMIT"`).
  Limit,
  /// Market order (`"MARKET"`).
  Market,
  /// Conditional stop/trigger order (`"CONDITIONAL"`).
  Conditional,
  /// Standalone take-profit / stop-loss order (`"TPSL"`).
  Tpsl,
  /// Time-weighted average price order (`"TWAP"`).
  Twap,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Limit => "LIMIT",
      Self::Market => "MARKET",
      Self::Conditional => "CONDITIONAL",
      Self::Tpsl => "TPSL",
      Self::Twap => "TWAP",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "LIMIT" => Some(Self::Limit),
      "MARKET" => Some(Self::Market),
      "CONDITIONAL" => Some(Self::Conditional),
      "TPSL" => Some(Self::Tpsl),
      "TWAP" => Some(Self::Twap),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderType, "an order type string");

/// Order lifecycle state.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderStatus {
  /// Unknown status (`"UNKNOWN"`).
  Unknown,
  /// Accepted and open on the book (`"NEW"`).
  New,
  /// Conditional / TP-SL order waiting for trigger (`"UNTRIGGERED"`).
  Untriggered,
  /// Partially filled and still resting (`"PARTIALLY_FILLED"`).
  PartiallyFilled,
  /// Completely filled (`"FILLED"`).
  Filled,
  /// Cancelled before complete fill (`"CANCELLED"`).
  Cancelled,
  /// Expired past `expiryTime` (`"EXPIRED"`).
  Expired,
  /// Rejected (`"REJECTED"`).
  Rejected,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN",
      Self::New => "NEW",
      Self::Untriggered => "UNTRIGGERED",
      Self::PartiallyFilled => "PARTIALLY_FILLED",
      Self::Filled => "FILLED",
      Self::Cancelled => "CANCELLED",
      Self::Expired => "EXPIRED",
      Self::Rejected => "REJECTED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN" => Some(Self::Unknown),
      "NEW" => Some(Self::New),
      "UNTRIGGERED" => Some(Self::Untriggered),
      "PARTIALLY_FILLED" => Some(Self::PartiallyFilled),
      "FILLED" => Some(Self::Filled),
      "CANCELLED" => Some(Self::Cancelled),
      "EXPIRED" => Some(Self::Expired),
      "REJECTED" => Some(Self::Rejected),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderStatus, "an order status string");

/// Detailed reason explaining why an order was cancelled or rejected.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderStatusReason {
  /// Unknown reason (`"UNKNOWN"`).
  Unknown,
  /// No failure reason (`"NONE"`).
  None,
  /// Unknown market (`"UNKNOWN_MARKET"`).
  UnknownMarket,
  /// Disabled market (`"DISABLED_MARKET"`).
  DisabledMarket,
  /// Insufficient available margin or balance (`"NOT_ENOUGH_FUNDS"`).
  NotEnoughFunds,
  /// Insufficient book liquidity for immediate execution (`"NO_LIQUIDITY"`).
  NoLiquidity,
  /// Invalid fee parameter (`"INVALID_FEE"`).
  InvalidFee,
  /// Invalid order quantity (`"INVALID_QTY"`).
  InvalidQty,
  /// Invalid order price (`"INVALID_PRICE"`).
  InvalidPrice,
  /// Invalid order notional value (`"INVALID_VALUE"`).
  InvalidValue,
  /// Unknown account (`"UNKNOWN_ACCOUNT"`).
  UnknownAccount,
  /// Cancelled by self-trade protection (`"SELF_TRADE_PROTECTION"`).
  SelfTradeProtection,
  /// Post-only order would have crossed the book (`"POST_ONLY_FAILED"`).
  PostOnlyFailed,
  /// Reduce-only order could not reduce the position (`"REDUCE_ONLY_FAILED"`).
  ReduceOnlyFailed,
  /// Invalid order expiry timestamp (`"INVALID_EXPIRE_TIME"`).
  InvalidExpireTime,
  /// Conflicting position-level TP/SL order (`"POSITION_TPSL_CONFLICT"`).
  PositionTpslConflict,
  /// Invalid leverage (`"INVALID_LEVERAGE"`).
  InvalidLeverage,
  /// Target order for cancel-replace was not found (`"PREV_ORDER_NOT_FOUND"`).
  PrevOrderNotFound,
  /// Target order for cancel-replace was already triggered (`"PREV_ORDER_TRIGGERED"`).
  PrevOrderTriggered,
  /// Opposite TP/SL leg filled (`"TPSL_OTHER_SIDE_FILLED"`).
  TpslOtherSideFilled,
  /// Conflicting previous order (`"PREV_ORDER_CONFLICT"`).
  PrevOrderConflict,
  /// Order was atomically replaced (`"ORDER_REPLACED"`).
  OrderReplaced,
  /// Market is in post-only mode (`"POST_ONLY_MODE"`).
  PostOnlyMode,
  /// Market is in reduce-only mode (`"REDUCE_ONLY_MODE"`).
  ReduceOnlyMode,
  /// Market trading is currently off (`"TRADING_OFF_MODE"`).
  TradingOffMode,
  /// Account has negative equity (`"NEGATIVE_EQUITY"`).
  NegativeEquity,
  /// Account is currently under liquidation (`"ACCOUNT_LIQUIDATION"`).
  AccountLiquidation,
  /// Reduce-only order cancelled because the position was fully closed (`"POSITION_FULLY_CLOSED"`).
  PositionFullyClosed,
  /// Order request expired before processing (`"EXPIRED_REQUEST"`).
  ExpiredRequest,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderStatusReason {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN",
      Self::None => "NONE",
      Self::UnknownMarket => "UNKNOWN_MARKET",
      Self::DisabledMarket => "DISABLED_MARKET",
      Self::NotEnoughFunds => "NOT_ENOUGH_FUNDS",
      Self::NoLiquidity => "NO_LIQUIDITY",
      Self::InvalidFee => "INVALID_FEE",
      Self::InvalidQty => "INVALID_QTY",
      Self::InvalidPrice => "INVALID_PRICE",
      Self::InvalidValue => "INVALID_VALUE",
      Self::UnknownAccount => "UNKNOWN_ACCOUNT",
      Self::SelfTradeProtection => "SELF_TRADE_PROTECTION",
      Self::PostOnlyFailed => "POST_ONLY_FAILED",
      Self::ReduceOnlyFailed => "REDUCE_ONLY_FAILED",
      Self::InvalidExpireTime => "INVALID_EXPIRE_TIME",
      Self::PositionTpslConflict => "POSITION_TPSL_CONFLICT",
      Self::InvalidLeverage => "INVALID_LEVERAGE",
      Self::PrevOrderNotFound => "PREV_ORDER_NOT_FOUND",
      Self::PrevOrderTriggered => "PREV_ORDER_TRIGGERED",
      Self::TpslOtherSideFilled => "TPSL_OTHER_SIDE_FILLED",
      Self::PrevOrderConflict => "PREV_ORDER_CONFLICT",
      Self::OrderReplaced => "ORDER_REPLACED",
      Self::PostOnlyMode => "POST_ONLY_MODE",
      Self::ReduceOnlyMode => "REDUCE_ONLY_MODE",
      Self::TradingOffMode => "TRADING_OFF_MODE",
      Self::NegativeEquity => "NEGATIVE_EQUITY",
      Self::AccountLiquidation => "ACCOUNT_LIQUIDATION",
      Self::PositionFullyClosed => "POSITION_FULLY_CLOSED",
      Self::ExpiredRequest => "EXPIRED_REQUEST",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN" => Some(Self::Unknown),
      "NONE" => Some(Self::None),
      "UNKNOWN_MARKET" => Some(Self::UnknownMarket),
      "DISABLED_MARKET" => Some(Self::DisabledMarket),
      "NOT_ENOUGH_FUNDS" => Some(Self::NotEnoughFunds),
      "NO_LIQUIDITY" => Some(Self::NoLiquidity),
      "INVALID_FEE" => Some(Self::InvalidFee),
      "INVALID_QTY" => Some(Self::InvalidQty),
      "INVALID_PRICE" => Some(Self::InvalidPrice),
      "INVALID_VALUE" => Some(Self::InvalidValue),
      "UNKNOWN_ACCOUNT" => Some(Self::UnknownAccount),
      "SELF_TRADE_PROTECTION" => Some(Self::SelfTradeProtection),
      "POST_ONLY_FAILED" => Some(Self::PostOnlyFailed),
      "REDUCE_ONLY_FAILED" => Some(Self::ReduceOnlyFailed),
      "INVALID_EXPIRE_TIME" => Some(Self::InvalidExpireTime),
      "POSITION_TPSL_CONFLICT" => Some(Self::PositionTpslConflict),
      "INVALID_LEVERAGE" => Some(Self::InvalidLeverage),
      "PREV_ORDER_NOT_FOUND" => Some(Self::PrevOrderNotFound),
      "PREV_ORDER_TRIGGERED" => Some(Self::PrevOrderTriggered),
      "TPSL_OTHER_SIDE_FILLED" => Some(Self::TpslOtherSideFilled),
      "PREV_ORDER_CONFLICT" => Some(Self::PrevOrderConflict),
      "ORDER_REPLACED" => Some(Self::OrderReplaced),
      "POST_ONLY_MODE" => Some(Self::PostOnlyMode),
      "REDUCE_ONLY_MODE" => Some(Self::ReduceOnlyMode),
      "TRADING_OFF_MODE" => Some(Self::TradingOffMode),
      "NEGATIVE_EQUITY" => Some(Self::NegativeEquity),
      "ACCOUNT_LIQUIDATION" => Some(Self::AccountLiquidation),
      "POSITION_FULLY_CLOSED" => Some(Self::PositionFullyClosed),
      "EXPIRED_REQUEST" => Some(Self::ExpiredRequest),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderStatusReason, "an order status reason string");

/// Reference price source used to evaluate conditional or TP/SL triggers.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TriggerPriceType {
  /// Unknown trigger price source (`"UNKNOWN"`).
  Unknown,
  /// Mark price (`"MARK"`).
  Mark,
  /// Index price (`"INDEX"`).
  Index,
  /// Last traded price (`"LAST"`).
  Last,
  /// Mid-book price (`"MID"`).
  Mid,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TriggerPriceType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN",
      Self::Mark => "MARK",
      Self::Index => "INDEX",
      Self::Last => "LAST",
      Self::Mid => "MID",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN" => Some(Self::Unknown),
      "MARK" => Some(Self::Mark),
      "INDEX" => Some(Self::Index),
      "LAST" => Some(Self::Last),
      "MID" => Some(Self::Mid),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TriggerPriceType, "a trigger price type string");

/// Execution classification of a public or account trade (`tT` / `tradeType`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TradeType {
  /// Normal matched trade (`"TRADE"`).
  Trade,
  /// Liquidation fill (`"LIQUIDATION"`).
  Liquidation,
  /// Auto-deleveraging fill (`"DELEVERAGE"`).
  Deleverage,
  /// Position force-closed by Extended (`"FORCE_CLOSE"`).
  ForceClose,
  /// Migration conversion of a spot stablecoin balance into the collateral asset (`"CONVERSION"`).
  Conversion,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TradeType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Trade => "TRADE",
      Self::Liquidation => "LIQUIDATION",
      Self::Deleverage => "DELEVERAGE",
      Self::ForceClose => "FORCE_CLOSE",
      Self::Conversion => "CONVERSION",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "TRADE" => Some(Self::Trade),
      "LIQUIDATION" => Some(Self::Liquidation),
      "DELEVERAGE" => Some(Self::Deleverage),
      "FORCE_CLOSE" => Some(Self::ForceClose),
      "CONVERSION" => Some(Self::Conversion),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TradeType, "a trade type string");

/// Deposit settlement status.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum DepositStatus {
  /// Deposit created (`"CREATED"`).
  Created,
  /// Deposit credited to account (`"PROCESSED"`).
  Processed,
  /// Deposit rejected (`"REJECTED"`).
  Rejected,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl DepositStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Created => "CREATED",
      Self::Processed => "PROCESSED",
      Self::Rejected => "REJECTED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "CREATED" => Some(Self::Created),
      "PROCESSED" => Some(Self::Processed),
      "REJECTED" => Some(Self::Rejected),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(DepositStatus, "a deposit status string");

/// Withdrawal settlement status.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WithdrawalStatus {
  /// Withdrawal request created (`"CREATED"`).
  Created,
  /// Withdrawal in progress on-chain (`"IN_PROGRESS"`).
  InProgress,
  /// Ready for on-chain claim (`"READY_FOR_CLAIM"`).
  ReadyForClaim,
  /// Completed (`"COMPLETED"`).
  Completed,
  /// Rejected (`"REJECTED"`).
  Rejected,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WithdrawalStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Created => "CREATED",
      Self::InProgress => "IN_PROGRESS",
      Self::ReadyForClaim => "READY_FOR_CLAIM",
      Self::Completed => "COMPLETED",
      Self::Rejected => "REJECTED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "CREATED" => Some(Self::Created),
      "IN_PROGRESS" => Some(Self::InProgress),
      "READY_FOR_CLAIM" => Some(Self::ReadyForClaim),
      "COMPLETED" => Some(Self::Completed),
      "REJECTED" => Some(Self::Rejected),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WithdrawalStatus, "a withdrawal status string");

/// Type of account asset movement returned by `GET /api/v1/user/assetOperations`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum AssetOperationType {
  /// Deposit (`"DEPOSIT"`).
  Deposit,
  /// Standard withdrawal (`"WITHDRAWAL"`).
  Withdrawal,
  /// Internal sub-account transfer (`"TRANSFER"`).
  Transfer,
  /// Fast bridge withdrawal (`"FAST_WITHDRAWAL"`).
  FastWithdrawal,
  /// Slow on-chain withdrawal (`"SLOW_WITHDRAWAL"`).
  SlowWithdrawal,
  /// Testnet faucet / reward claim (`"CLAIM"`).
  Claim,
  /// Deposit into the XVS liquidity vault (`"VAULT_DEPOSIT"`).
  VaultDeposit,
  /// Withdrawal from the XVS liquidity vault (`"VAULT_WITHDRAWAL"`).
  VaultWithdrawal,
  /// Liquidation of XVS liquidity vault shares (`"VAULT_SHARES_LIQUIDATION"`).
  VaultSharesLiquidation,
  /// Extended Builder Program rebate payout (`"BUILDER_REBATE"`).
  BuilderRebate,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AssetOperationType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Deposit => "DEPOSIT",
      Self::Withdrawal => "WITHDRAWAL",
      Self::Transfer => "TRANSFER",
      Self::FastWithdrawal => "FAST_WITHDRAWAL",
      Self::SlowWithdrawal => "SLOW_WITHDRAWAL",
      Self::Claim => "CLAIM",
      Self::VaultDeposit => "VAULT_DEPOSIT",
      Self::VaultWithdrawal => "VAULT_WITHDRAWAL",
      Self::VaultSharesLiquidation => "VAULT_SHARES_LIQUIDATION",
      Self::BuilderRebate => "BUILDER_REBATE",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "DEPOSIT" => Some(Self::Deposit),
      "WITHDRAWAL" => Some(Self::Withdrawal),
      "TRANSFER" => Some(Self::Transfer),
      "FAST_WITHDRAWAL" => Some(Self::FastWithdrawal),
      "SLOW_WITHDRAWAL" => Some(Self::SlowWithdrawal),
      "CLAIM" => Some(Self::Claim),
      "VAULT_DEPOSIT" => Some(Self::VaultDeposit),
      "VAULT_WITHDRAWAL" => Some(Self::VaultWithdrawal),
      "VAULT_SHARES_LIQUIDATION" => Some(Self::VaultSharesLiquidation),
      "BUILDER_REBATE" => Some(Self::BuilderRebate),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(AssetOperationType, "an asset operation type string");

/// Status of an account asset movement returned by `GET /api/v1/user/assetOperations`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum AssetOperationStatus {
  /// Unknown status (`"UNKNOWN"`).
  Unknown,
  /// Created (`"CREATED"`).
  Created,
  /// In progress (`"IN_PROGRESS"`).
  InProgress,
  /// Ready for claim (`"READY_FOR_CLAIM"`).
  ReadyForClaim,
  /// Completed (`"COMPLETED"`).
  Completed,
  /// Processed (`"PROCESSED"`).
  Processed,
  /// Rejected (`"REJECTED"`).
  Rejected,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AssetOperationStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN",
      Self::Created => "CREATED",
      Self::InProgress => "IN_PROGRESS",
      Self::ReadyForClaim => "READY_FOR_CLAIM",
      Self::Completed => "COMPLETED",
      Self::Processed => "PROCESSED",
      Self::Rejected => "REJECTED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN" => Some(Self::Unknown),
      "CREATED" => Some(Self::Created),
      "IN_PROGRESS" => Some(Self::InProgress),
      "READY_FOR_CLAIM" => Some(Self::ReadyForClaim),
      "COMPLETED" => Some(Self::Completed),
      "PROCESSED" => Some(Self::Processed),
      "REJECTED" => Some(Self::Rejected),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(AssetOperationStatus, "an asset operation status string");

/// Extended account or margin status (`"ACTIVE"`, `"FROZEN"`, `"SUSPENDED"`, `"INACTIVE"`,
/// `"MARGIN_CALL"`, `"LIQUIDATING"`, `"UNKNOWN"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum AccountStatus {
  /// Active account (`"ACTIVE"`).
  Active,
  /// Frozen account (`"FROZEN"`).
  Frozen,
  /// Suspended account (`"SUSPENDED"`).
  Suspended,
  /// Inactive account (`"INACTIVE"`).
  Inactive,
  /// Account in margin call (`"MARGIN_CALL"`).
  MarginCall,
  /// Account undergoing liquidation (`"LIQUIDATING"`).
  Liquidating,
  /// Unknown account margin status (`"UNKNOWN"`).
  Unknown,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AccountStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Active => "ACTIVE",
      Self::Frozen => "FROZEN",
      Self::Suspended => "SUSPENDED",
      Self::Inactive => "INACTIVE",
      Self::MarginCall => "MARGIN_CALL",
      Self::Liquidating => "LIQUIDATING",
      Self::Unknown => "UNKNOWN",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "ACTIVE" => Some(Self::Active),
      "FROZEN" => Some(Self::Frozen),
      "SUSPENDED" => Some(Self::Suspended),
      "INACTIVE" => Some(Self::Inactive),
      "MARGIN_CALL" => Some(Self::MarginCall),
      "LIQUIDATING" => Some(Self::Liquidating),
      "UNKNOWN" => Some(Self::Unknown),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(AccountStatus, "an account status string");

/// Order book update mode (`t` inside `WsOrderBookData`: `"SNAPSHOT"` or `"DELTA"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsOrderBookEventType {
  /// Full or BBO order book snapshot (`"SNAPSHOT"`).
  Snapshot,
  /// Incremental order book delta (`"DELTA"`).
  Delta,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WsOrderBookEventType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Snapshot => "SNAPSHOT",
      Self::Delta => "DELTA",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "SNAPSHOT" => Some(Self::Snapshot),
      "DELTA" => Some(Self::Delta),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WsOrderBookEventType, "a WebSocket orderbook event type");

/// Top-level `type` discriminator on WebSocket v1 envelopes (omitted on `publicTrades`, `funding`,
/// and `candles` streams).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsV1EventType {
  /// Order book snapshot (`"SNAPSHOT"`).
  Snapshot,
  /// Order book delta (`"DELTA"`).
  Delta,
  /// Mark price push (`"MP"`).
  Mp,
  /// Index price push (`"IP"`).
  Ip,
  /// Account order update (`"ORDER"`).
  Order,
  /// Account trade fill (`"TRADE"`).
  Trade,
  /// Account balance update (`"BALANCE"`).
  Balance,
  /// Account position update (`"POSITION"`).
  Position,
  /// Account spot balance update (`"SPOT_BALANCE"`).
  SpotBalance,
  /// Account deposit status update (`"DEPOSIT"`).
  Deposit,
  /// Account withdrawal status update (`"WITHDRAWAL"`).
  Withdrawal,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WsV1EventType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Snapshot => "SNAPSHOT",
      Self::Delta => "DELTA",
      Self::Mp => "MP",
      Self::Ip => "IP",
      Self::Order => "ORDER",
      Self::Trade => "TRADE",
      Self::Balance => "BALANCE",
      Self::Position => "POSITION",
      Self::SpotBalance => "SPOT_BALANCE",
      Self::Deposit => "DEPOSIT",
      Self::Withdrawal => "WITHDRAWAL",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "SNAPSHOT" => Some(Self::Snapshot),
      "DELTA" => Some(Self::Delta),
      "MP" => Some(Self::Mp),
      "IP" => Some(Self::Ip),
      "ORDER" => Some(Self::Order),
      "TRADE" => Some(Self::Trade),
      "BALANCE" => Some(Self::Balance),
      "POSITION" => Some(Self::Position),
      "SPOT_BALANCE" => Some(Self::SpotBalance),
      "DEPOSIT" => Some(Self::Deposit),
      "WITHDRAWAL" => Some(Self::Withdrawal),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WsV1EventType, "a WebSocket v1 event type");

/// Namespaced `type` discriminator on WebSocket v2 `/v2/rpc` push envelopes.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsV2EventType {
  /// Order book snapshot (`"ORDERBOOKS.SNAPSHOT"`).
  OrderbooksSnapshot,
  /// Order book incremental delta (`"ORDERBOOKS.DELTA"`).
  OrderbooksDelta,
  /// Public trades batch (`"TRADES"`).
  Trades,
  /// Funding rate update (`"FUNDING_RATES"`).
  FundingRates,
  /// Mark price update (`"PRICES.MP"`, accepting legacy alias `"PRICES.MARK"`).
  PricesMark,
  /// Index price update (`"PRICES.IP"`, accepting legacy alias `"PRICES.INDEX"`).
  PricesIndex,
  /// Candle batch (`"CANDLES"`).
  Candles,
  /// Account position update (`"ACCOUNT.POSITION"`).
  AccountPosition,
  /// Account order update (`"ACCOUNT.ORDER"`).
  AccountOrder,
  /// Account trade fill (`"ACCOUNT.TRADE"`).
  AccountTrade,
  /// Account balance update (`"ACCOUNT.BALANCE"`).
  AccountBalance,
  /// Account spot balance update (`"ACCOUNT.SPOT_BALANCE"`).
  AccountSpotBalance,
  /// Account deposit update (`"ACCOUNT.DEPOSIT"`).
  AccountDeposit,
  /// Account withdrawal update (`"ACCOUNT.WITHDRAWAL"`).
  AccountWithdrawal,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WsV2EventType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::OrderbooksSnapshot => "ORDERBOOKS.SNAPSHOT",
      Self::OrderbooksDelta => "ORDERBOOKS.DELTA",
      Self::Trades => "TRADES",
      Self::FundingRates => "FUNDING_RATES",
      Self::PricesMark => "PRICES.MP",
      Self::PricesIndex => "PRICES.IP",
      Self::Candles => "CANDLES",
      Self::AccountPosition => "ACCOUNT.POSITION",
      Self::AccountOrder => "ACCOUNT.ORDER",
      Self::AccountTrade => "ACCOUNT.TRADE",
      Self::AccountBalance => "ACCOUNT.BALANCE",
      Self::AccountSpotBalance => "ACCOUNT.SPOT_BALANCE",
      Self::AccountDeposit => "ACCOUNT.DEPOSIT",
      Self::AccountWithdrawal => "ACCOUNT.WITHDRAWAL",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "ORDERBOOKS.SNAPSHOT" => Some(Self::OrderbooksSnapshot),
      "ORDERBOOKS.DELTA" => Some(Self::OrderbooksDelta),
      "TRADES" => Some(Self::Trades),
      "FUNDING_RATES" => Some(Self::FundingRates),
      "PRICES.MP" | "PRICES.MARK" => Some(Self::PricesMark),
      "PRICES.IP" | "PRICES.INDEX" => Some(Self::PricesIndex),
      "CANDLES" => Some(Self::Candles),
      "ACCOUNT.POSITION" => Some(Self::AccountPosition),
      "ACCOUNT.ORDER" => Some(Self::AccountOrder),
      "ACCOUNT.TRADE" => Some(Self::AccountTrade),
      "ACCOUNT.BALANCE" => Some(Self::AccountBalance),
      "ACCOUNT.SPOT_BALANCE" => Some(Self::AccountSpotBalance),
      "ACCOUNT.DEPOSIT" => Some(Self::AccountDeposit),
      "ACCOUNT.WITHDRAWAL" => Some(Self::AccountWithdrawal),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WsV2EventType, "a WebSocket v2 event type");
