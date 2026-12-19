//! Order placement, Stark settlement payloads, order lifecycle read models, mass-cancel
//! requests, and account trade fills.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{
    OrderPriceType, OrderStatus, OrderStatusReason, OrderTpslType, OrderType,
    SelfTradeProtectionLevel, Side, TimeInForce, TradeType, TriggerDirection, TriggerPriceType,
  },
  ids::{
    AccountId, BuilderId, ExternalOrderId, MarketName, Nonce, OrderId, StarkFeltHex, TimestampMs,
    TimestampSec, TradeId, VaultId,
  },
  rest::builder::BuilderConfig,
};

/// Stark-curve ECDSA signature components `(r, s)` encoded as `"0x..."` hex strings.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StarkSignature {
  /// ECDSA `r` coordinate (`0x`-prefixed hex).
  r: StarkFeltHex,
  /// ECDSA `s` coordinate (`0x`-prefixed hex).
  s: StarkFeltHex,
}

/// SNIP-12 / Starknet order settlement object attached to [`NewOrderRequest`] and [`TpslTrigger`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StarkSettlement {
  /// Stark-curve ECDSA signature over the SNIP-12 `Order` hash.
  signature: StarkSignature,
  /// Signer's Stark public key (`0x`-prefixed hex).
  stark_key: StarkFeltHex,
  /// Collateral vault / position ID (serialized as a decimal JSON string on the wire).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_str")
  )]
  collateral_position: VaultId,
}

/// SNIP-12 `LimitOrder` settlement payload used for XVS vault deposits and withdrawals
/// (`POST /api/v1/vault/user/{deposits,withdrawals}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LimitOrderSettlement {
  /// Stark-curve ECDSA signature over the SNIP-12 `LimitOrder` hash.
  signature: StarkSignature,
  /// Signer's Stark public key (`0x`-prefixed hex).
  stark_key: StarkFeltHex,
  /// Source collateral vault / position ID.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_str")
  )]
  source_position: VaultId,
  /// Receiving vault / position ID.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_str")
  )]
  receive_position: VaultId,
  /// Settlement expiration timestamp in Unix **seconds** (includes 14-day buffer).
  expiration_timestamp: TimestampSec,
  /// Settlement salt / nonce.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::nonce_as_str"))]
  nonce: Nonce,
}

/// Optional scaled Stark settlement amounts attached to order requests for server-side
/// signature debugging.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DebuggingOrderAmounts {
  /// Scaled collateral amount signed in the Stark order hash.
  collateral_amount: Decimal,
  /// Scaled fee amount signed in the Stark order hash.
  fee_amount: Decimal,
  /// Scaled synthetic / base asset amount signed in the Stark order hash.
  synthetic_amount: Decimal,
}

/// Trigger condition for a `CONDITIONAL` order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ConditionalTrigger {
  /// Price threshold that activates the conditional order.
  trigger_price: Decimal,
  /// Reference price source (`MARK`, `INDEX`, `LAST`, `MID`).
  trigger_price_type: TriggerPriceType,
  /// Crossing direction (`UP` or `DOWN`).
  direction: TriggerDirection,
  /// Execution price mode upon trigger (`MARKET` or `LIMIT`).
  execution_price_type: OrderPriceType,
}

/// Signed take-profit or stop-loss trigger leg attached to [`NewOrderRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TpslTrigger {
  /// Price threshold that triggers this TP or SL leg.
  trigger_price: Decimal,
  /// Reference price source (`MARK`, `INDEX`, `LAST`, `MID`).
  trigger_price_type: TriggerPriceType,
  /// Execution price when triggered.
  price: Decimal,
  /// Execution price mode (`MARKET` or `LIMIT`).
  price_type: OrderPriceType,
  /// Independent Stark settlement signed for this TP/SL leg.
  settlement: StarkSettlement,
  /// Optional scaled settlement amounts for debugging signature mismatches.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  debugging_amounts: Option<DebuggingOrderAmounts>,
}

/// RFQ quote-walk parameters nested under `rfq` on [`NewOrderRequest`].
///
/// Note that `start_price` / `rfqStartPrice` is explicitly excluded from the SNIP-12 Stark
/// settlement signature.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateOrderRfq {
  /// Optional initial quote-walk start price.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  start_price: Option<Decimal>,
  /// Optional maximum number of quote-walk reprice steps.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_reprice_steps: Option<u32>,
}

/// Request payload for `POST /api/v1/user/order` (CLOB perp & spot) and
/// `POST /api/v1/user/order/rfq` (RFQ markets).
///
/// Routing invariant: non-RFQ markets MUST be posted to `/api/v1/user/order` and RFQ markets
/// (`Market::is_rfq() == true`) MUST be posted to `/api/v1/user/order/rfq`; mismatched routing
/// returns error `1009 ActionNotAllowed`.
///
/// When Builder Program fields (`builder_id`, `builder_fee`) are attached, `builder_fee` must be
/// added to the base fee rate when computing the signed Stark settlement `fee_amount`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(attrs(
    inline,
    allow(
      clippy::too_many_arguments,
      reason = "Extended order placement wire payload has 11 required fields"
    )
  )),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NewOrderRequest {
  /// Client-assigned external order identifier (`id` on placement; echoed as `externalId`).
  id: ExternalOrderId,
  /// Target market symbol.
  market: MarketName,
  /// Order execution type (`LIMIT`, `MARKET`, `CONDITIONAL`, `TPSL`, `TWAP`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Order direction (`BUY` or `SELL`).
  side: Side,
  /// Order quantity in base units (`"0"` for standalone position-level `TPSL`).
  qty: Decimal,
  /// Order limit or worst-acceptable execution price.
  price: Decimal,
  /// Restrict order to only reducing an existing position.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reduce_only: bool,
  /// Require order to rest on the book as maker liquidity (required for `TimeInForce::Tob`).
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  post_only: bool,
  /// Time-in-force policy (`GTT`, `IOC`, `TOB`).
  time_in_force: TimeInForce,
  /// Order expiration timestamp in Unix **milliseconds**.
  expiry_epoch_millis: TimestampMs,
  /// Maximum fee rate covered by the Stark signature (base fee rate; builder fee is tracked separately).
  fee: Decimal,
  /// Order settlement salt / nonce (serialized as a decimal JSON string).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::nonce_as_str"))]
  nonce: Nonce,
  /// Self-trade protection level (`DISABLED`, `ACCOUNT`, `CLIENT`).
  self_trade_protection_level: SelfTradeProtectionLevel,
  /// Signed Stark settlement payload (`None` for standalone `type: "TPSL"` orders).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  settlement: Option<StarkSettlement>,
  /// Optional external order ID to atomically cancel-replace.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cancel_id: Option<ExternalOrderId>,
  /// Optional conditional trigger configuration (`type: "CONDITIONAL"`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger: Option<ConditionalTrigger>,
  /// Optional TP/SL attachment scope (`ORDER` or `POSITION`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tp_sl_type: Option<OrderTpslType>,
  /// Optional attached take-profit leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  take_profit: Option<TpslTrigger>,
  /// Optional attached stop-loss leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_loss: Option<TpslTrigger>,
  /// Optional Extended Builder Program identifier (`builderId`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_id: Option<BuilderId>,
  /// Optional Extended Builder Program fee rate fraction (`builderFee`, serialized as a string).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<Decimal>,
  /// Optional nested RFQ quote-walk configuration (Python SDK `NewOrderModel` wire format).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rfq: Option<CreateOrderRfq>,
  /// Optional top-level RFQ start price (REST documentation wire format; excluded from signature).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rfq_start_price: Option<Decimal>,
  /// Optional scaled Stark settlement amounts for server-side signature debugging.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  debugging_amounts: Option<DebuggingOrderAmounts>,
}

impl NewOrderRequest {
  /// Attaches both `builder_id` and `builder_fee` from a validated [`BuilderConfig`].
  #[inline]
  #[must_use]
  pub fn with_builder_config(mut self, config: BuilderConfig) -> Self {
    self.builder_id = Some(config.builder_id());
    self.builder_fee = Some(config.builder_fee());
    self
  }
}

/// Acceptance acknowledgement returned by `POST /api/v1/user/order` and
/// `POST /api/v1/user/order/rfq`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PlacedOrder {
  /// Exchange-assigned snowflake order ID.
  id: OrderId,
  /// Echoed client-assigned external order ID.
  external_id: ExternalOrderId,
}

/// TWAP execution schedule metadata nested under `twap` on [`Order`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderTwap {
  /// Total duration of the TWAP execution in seconds (`durationSeconds`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  duration_seconds: Option<u64>,
  /// Interval between TWAP child orders in seconds (`frequencySeconds`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  frequency_seconds: Option<u64>,
  /// Whether TWAP execution timing is randomised (`randomise`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  randomise: Option<bool>,
}

/// Read-model view of an attached take-profit or stop-loss trigger leg on [`Order`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenOrderTpslTrigger {
  /// Trigger price threshold.
  trigger_price: Decimal,
  /// Reference price source (`MARK`, `INDEX`, `LAST`, `MID`).
  trigger_price_type: TriggerPriceType,
  /// Execution limit or market price when triggered.
  price: Decimal,
  /// Execution price mode (`MARKET` or `LIMIT`).
  price_type: OrderPriceType,
  /// Optional current lifecycle status of this trigger leg.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<OrderStatus>,
  /// Optional legacy StarkEx signature string echoed on historical order responses.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stark_ex_signature: Option<Utf8Bytes>,
}

/// Open or historical order record returned by `GET /api/v1/user/orders`, `/orders/history`,
/// `/orders/{id}`, `/orders/external/{externalId}`, and WS `ORDER` pushes.
///
/// Accepts both `"expiryTime"` (Python SDK) and `"expireTime"` (REST documentation alias) during
/// deserialization.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Order {
  /// Exchange-assigned snowflake order ID.
  id: OrderId,
  /// Owning account identifier.
  account_id: AccountId,
  /// Client-assigned external order ID.
  external_id: ExternalOrderId,
  /// Market symbol (perpetual or spot).
  market: MarketName,
  /// Order execution type (`LIMIT`, `MARKET`, `CONDITIONAL`, `TPSL`, `TWAP`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Order direction (`BUY` or `SELL`).
  side: Side,
  /// Current lifecycle status.
  status: OrderStatus,
  /// Cancellation or rejection reason, if applicable.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status_reason: Option<OrderStatusReason>,
  /// Limit or order price (`None` for standalone position-level TP/SL orders).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price: Option<Decimal>,
  /// Volume-weighted average fill price, if any quantity has executed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  average_price: Option<Decimal>,
  /// Optional initial RFQ quote-walk start price (`rfqStartPrice`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rfq_start_price: Option<Decimal>,
  /// Original order quantity in base units.
  qty: Decimal,
  /// Filled quantity so far in base units.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  filled_qty: Option<Decimal>,
  /// Cancelled quantity in base units, if reported.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cancelled_qty: Option<Decimal>,
  /// Whether the order is reduce-only.
  #[cfg_attr(feature = "serde", serde(default))]
  reduce_only: bool,
  /// Whether the order is post-only.
  #[cfg_attr(feature = "serde", serde(default))]
  post_only: bool,
  /// Whether the order is a chase order (`chaseOrder`), if reported.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chase_order: Option<bool>,
  /// Cumulative fee paid on fills (`payedFee` on Extended's wire schema).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  payed_fee: Option<Decimal>,
  /// Time-in-force policy.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time_in_force: Option<TimeInForce>,
  /// Self-trade protection level.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  self_trade_protection_level: Option<SelfTradeProtectionLevel>,
  /// Conditional trigger parameters, if this is a conditional order.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger: Option<ConditionalTrigger>,
  /// TP/SL scope, if applicable (accepts both `"tpSlType"` and `"tpslType"`).
  #[cfg_attr(
    feature = "serde",
    serde(alias = "tpslType", default, skip_serializing_if = "Option::is_none")
  )]
  tp_sl_type: Option<OrderTpslType>,
  /// Attached take-profit trigger leg, if any.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  take_profit: Option<OpenOrderTpslTrigger>,
  /// Attached stop-loss trigger leg, if any.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_loss: Option<OpenOrderTpslTrigger>,
  /// TWAP schedule metadata for `TWAP` orders, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  twap: Option<OrderTwap>,
  /// Identifier of the replaced order when created through cancel-replace (`prevOrderId`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  prev_order_id: Option<Utf8Bytes>,
  /// Extended Builder Program identifier attached to this order, if any.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_id: Option<BuilderId>,
  /// Extended Builder Program fee rate attached to this order, if any.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<Decimal>,
  /// Order creation timestamp in Unix milliseconds.
  created_time: TimestampMs,
  /// Last state update timestamp in Unix milliseconds.
  updated_time: TimestampMs,
  /// Order expiry timestamp in Unix milliseconds (accepts both `"expiryTime"` and `"expireTime"`).
  #[cfg_attr(
    feature = "serde",
    serde(alias = "expireTime", default, skip_serializing_if = "Option::is_none")
  )]
  expiry_time: Option<TimestampMs>,
}

/// Request payload for `POST /api/v1/user/order/massCancel`.
///
/// Extended requires at least one filter criterion (`order_ids`, `external_order_ids`, `markets`,
/// or `cancel_all == Some(true)`); sending an empty filter returns error `1147`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MassCancelRequest {
  /// Specific exchange order IDs to cancel.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_ids: Option<ThinVec<OrderId>>,
  /// Specific client external order IDs to cancel.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  external_order_ids: Option<ThinVec<ExternalOrderId>>,
  /// Markets whose open orders should be cancelled.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  markets: Option<ThinVec<MarketName>>,
  /// When `Some(true)`, cancels all open orders across all markets on the account.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cancel_all: Option<bool>,
}

impl MassCancelRequest {
  /// Returns `true` if no cancellation filter is active (which the exchange rejects with `1147`).
  #[inline]
  pub fn is_empty_filter(&self) -> bool {
    self.order_ids.as_ref().is_none_or(ThinVec::is_empty)
      && self
        .external_order_ids
        .as_ref()
        .is_none_or(ThinVec::is_empty)
      && self.markets.as_ref().is_none_or(ThinVec::is_empty)
      && !matches!(self.cancel_all, Some(true))
  }
}

/// Private trade fill record returned by `GET /api/v1/user/trades` and WS `TRADE` pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountTrade {
  /// Unique trade identifier.
  id: TradeId,
  /// Owning account identifier.
  account_id: AccountId,
  /// Market symbol (perpetual or spot).
  market: MarketName,
  /// Exchange order identifier that generated this fill.
  order_id: OrderId,
  /// Client external order identifier, if present (accepts both `"externalOrderId"` and `"externalId"`).
  #[cfg_attr(
    feature = "serde",
    serde(alias = "externalId", default, skip_serializing_if = "Option::is_none")
  )]
  external_order_id: Option<ExternalOrderId>,
  /// Fill direction (`BUY` or `SELL`).
  side: Side,
  /// Fill execution price.
  price: Decimal,
  /// Filled base quantity.
  qty: Decimal,
  /// Notional value in collateral.
  value: Decimal,
  /// Trading fee charged on this fill.
  fee: Decimal,
  /// Execution classification (`TRADE`, `LIQUIDATION`, `DELEVERAGE`).
  trade_type: TradeType,
  /// Fill timestamp in Unix milliseconds.
  created_time: TimestampMs,
  /// `true` if this account was the taker; `false` if maker.
  is_taker: bool,
  /// Extended Builder Program identifier attributed to this fill, if any.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_id: Option<BuilderId>,
  /// Extended Builder Program fee charged on this fill, if any.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<Decimal>,
}
