//! Extended Builder Program configuration, dashboard stats, and builder trade reporting models.

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{decimal::Decimal, error::InvalidBuilderFeeError, ids::BuilderId};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{
  enums::{Side, TradeType},
  ids::{AccountId, MarketName, OrderId, TimestampMs, TradeId},
};

/// Default program-wide maximum Extended Builder Program fee rate (`0.0012` = 12 bps).
pub const MAX_DEFAULT_BUILDER_FEE: Decimal = Decimal::from_parts(12, 0, 0, false, 4);

/// First-class Extended Builder Program configuration attached to orders and fee calculations.
///
/// Extended pays 100% of `builderFee` directly to the builder's account daily at 00:00 UTC.
/// When configured on an order, `builder_fee` must be added to the base fee rate before computing
/// the signed Stark settlement `fee_amount`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderConfig {
  /// Registered Extended builder identifier (`builderId`).
  builder_id: BuilderId,
  /// Builder fee rate fraction (for example, `"0.0001"` = 1 bp, up to `"0.0012"` = 12 bps).
  builder_fee: Decimal,
}

impl BuilderConfig {
  /// Validates and constructs a [`BuilderConfig`] against [`MAX_DEFAULT_BUILDER_FEE`] (`0.0012`).
  #[inline]
  pub fn try_new(
    builder_id: BuilderId,
    builder_fee: Decimal,
  ) -> Result<Self, InvalidBuilderFeeError> {
    Self::try_new_with_cap(builder_id, builder_fee, MAX_DEFAULT_BUILDER_FEE)
  }

  /// Validates and constructs a [`BuilderConfig`] against a dynamic per-market cap (such as
  /// `TradingFee::builder_fee_rate`).
  #[inline]
  pub fn try_new_with_cap(
    builder_id: BuilderId,
    builder_fee: Decimal,
    max_fee: Decimal,
  ) -> Result<Self, InvalidBuilderFeeError> {
    if builder_fee.is_negative() || max_fee.is_negative() || builder_fee > max_fee {
      Err(InvalidBuilderFeeError::new(builder_fee, max_fee))
    } else {
      Ok(Self {
        builder_id,
        builder_fee,
      })
    }
  }

  /// Constructs a [`BuilderConfig`] without cap validation.
  #[inline]
  pub const fn new_unchecked(builder_id: BuilderId, builder_fee: Decimal) -> Self {
    Self {
      builder_id,
      builder_fee,
    }
  }

  /// Computes `base_fee_rate + builder_fee` for Stark settlement fee calculation, returning `None`
  /// on overflow.
  #[inline]
  pub fn effective_fee_rate(&self, base_fee_rate: Decimal) -> Option<Decimal> {
    base_fee_rate.checked_add(self.builder_fee)
  }
}

/// Cumulative builder statistics entry inside [`BuilderDashboard`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderTotalStats {
  /// Display name of the builder.
  #[view(get(const = false))]
  builder_name: Utf8Bytes,
  /// Cumulative matched volume attributed to the builder.
  volume: Decimal,
  /// Cumulative Extended protocol fees generated.
  extended_fees: Decimal,
  /// Number of unique active users routed through this builder.
  active_users: u64,
  /// Optional numeric builder identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_id: Option<BuilderId>,
  /// Optional cumulative builder fees earned.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fees: Option<Decimal>,
}

/// Per-day (`YYYY-MM-DD`) builder statistics entry inside [`BuilderDashboard`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderDailyStats {
  /// UTC calendar date in `YYYY-MM-DD` format.
  #[view(get(const = false))]
  date: Utf8Bytes,
  /// Display name of the builder.
  #[view(get(const = false))]
  builder_name: Utf8Bytes,
  /// Daily matched volume attributed to the builder.
  volume: Decimal,
  /// Daily Extended protocol fees generated.
  extended_fees: Decimal,
  /// Number of unique active users on `date`.
  active_users: u64,
  /// Optional numeric builder identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_id: Option<BuilderId>,
  /// Optional builder fees earned on `date`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fees: Option<Decimal>,
}

/// Aggregated Builder Program metrics returned by `GET /api/v1/info/builder/dashboard`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderDashboard {
  /// Cumulative all-time stats per builder.
  #[view(get(const = false))]
  total: ThinVec<BuilderTotalStats>,
  /// Rolling 24-hour stats per builder.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  day: ThinVec<BuilderTotalStats>,
  /// Rolling 7-day stats per builder.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  week: ThinVec<BuilderTotalStats>,
  /// Rolling 30-day stats per builder.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  month: ThinVec<BuilderTotalStats>,
  /// Daily breakdown stats (`YYYY-MM-DD`) per builder.
  #[view(get(const = false))]
  daily: ThinVec<BuilderDailyStats>,
}

/// Builder-attributed fill record returned by `GET /api/v1/builder/trades`.
///
/// Extended populates only the side (`maker*` or `taker*`) where the authenticated builder
/// participated; counterparty fields are explicitly `null` on the wire.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderTrade {
  /// Unique trade identifier.
  id: TradeId,
  /// Market symbol.
  market: MarketName,
  /// Fill execution price.
  price: Decimal,
  /// Fill base quantity.
  qty: Decimal,
  /// Fill notional value in collateral.
  value: Decimal,
  /// Execution timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Optional trade execution classification.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trade_type: Option<TradeType>,
  /// Maker account ID (`None` when builder was not on the maker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_account_id: Option<AccountId>,
  /// Maker order ID (`None` when builder was not on the maker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_order_id: Option<OrderId>,
  /// Maker order side (`None` when builder was not on the maker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_side: Option<Side>,
  /// Maker protocol fee (`None` when builder was not on the maker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_fee: Option<Decimal>,
  /// Builder fee earned on the maker side (`None` when builder was not on the maker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_builder_fee: Option<Decimal>,
  /// Builder ID attributed to the maker side.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_builder_id: Option<BuilderId>,
  /// Taker account ID (`None` when builder was not on the taker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  taker_account_id: Option<AccountId>,
  /// Taker order ID (`None` when builder was not on the taker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  taker_order_id: Option<OrderId>,
  /// Taker order side (`None` when builder was not on the taker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  taker_side: Option<Side>,
  /// Taker protocol fee (`None` when builder was not on the taker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  taker_fee: Option<Decimal>,
  /// Builder fee earned on the taker side (`None` when builder was not on the taker side).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  taker_builder_fee: Option<Decimal>,
  /// Builder ID attributed to the taker side.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  taker_builder_id: Option<BuilderId>,
}
