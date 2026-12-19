//! Private account, collateral/spot balance, position, funding, fee, leverage, rebate, and
//! asset operation wire models.

use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{AccountStatus, AssetOperationStatus, AssetOperationType, PositionSide},
  ids::{
    AccountId, AssetName, ClientId, MarketName, StarkFeltHex, TimestampMs, TimestampSec, VaultId,
  },
};

/// Account or sub-account metadata returned by `GET /api/v1/user/account/info` and
/// `GET /api/v1/user/accounts`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountInfo {
  /// Account identifier (accepts both `"accountId"` and `"id"`).
  #[cfg_attr(feature = "serde", serde(alias = "id"))]
  account_id: AccountId,
  /// Human-readable account label / description.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  description: Utf8Bytes,
  /// Zero-based sub-account index (up to 10 sub-accounts per wallet).
  account_index: u32,
  /// Account status (`ACTIVE`, `FROZEN`, `SUSPENDED`).
  status: AccountStatus,
  /// Starknet / Arc L2 public key.
  l2_key: StarkFeltHex,
  /// Starknet / Arc L2 vault / position identifier.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_int")
  )]
  l2_vault: VaultId,
  /// Optional bridge Starknet address associated with this account.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  bridge_starknet_address: Option<StarkFeltHex>,
  /// Optional client / builder partner ID.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_id: Option<ClientId>,
  /// Optional API key identifier associated with the authenticated request.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  api_key_id: Option<u64>,
  /// Optional index used to derive the sub-account's Stark key from the parent wallet.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  account_index_for_key_generation: Option<u32>,
}

/// Request payload for `PATCH /api/v1/user/account/info`.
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
pub struct UpdateAccountInfoRequest {
  /// Updated human-readable account description.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  description: Option<Utf8Bytes>,
}

/// Account collateral balance, margin, and spot equity summary returned by
/// `GET /api/v1/user/balance` and WS `BALANCE` pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Balance {
  /// Collateral asset name (typically `"USD"`).
  collateral_name: AssetName,
  /// Settled collateral balance.
  balance: Decimal,
  /// Optional account status echoed in balance snapshots.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<AccountStatus>,
  /// Total account equity including unrealised PnL and spot contribution.
  equity: Decimal,
  /// Margin available to open new orders.
  available_for_trade: Decimal,
  /// Margin currently available for withdrawal.
  available_for_withdrawal: Decimal,
  /// Unrealised PnL across open perpetual positions.
  unrealised_pnl: Decimal,
  /// Portion of unrealised PnL eligible for withdrawal.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  withdrawable_unrealised_pnl: Option<Decimal>,
  /// Current total initial margin requirement.
  initial_margin: Decimal,
  /// Current account margin ratio.
  margin_ratio: Decimal,
  /// Current aggregate notional exposure.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  exposure: Option<Decimal>,
  /// Current effective account leverage.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  leverage: Option<Decimal>,
  /// Total USD equity from held spot assets.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_equity: Option<Decimal>,
  /// Spot equity contributing to `available_for_trade` after haircut factors.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_equity_for_available_for_trade: Option<Decimal>,
  /// Collateral reserved for resting spot buy orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  collateral_reserved_for_spot_orders: Option<Decimal>,
  /// Optional account health score (`0..=1`, where `1` is the healthiest).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  account_health: Option<Decimal>,
  /// Last update timestamp in Unix **milliseconds**.
  updated_time: TimestampMs,
}

/// Per-asset spot holding returned by `GET /api/v1/user/spot/balances` and WS `SPOT_BALANCE` pushes.
///
/// **Timestamp unit quirk:** `updated_at` is encoded in Unix **seconds** ([`TimestampSec`]),
/// unlike `Balance.updated_time` and almost all other Extended timestamps which use milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotBalance {
  /// Owning account identifier, when included by the endpoint or stream.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  account_id: Option<AccountId>,
  /// Spot asset symbol (for example, `BTCSPOT`, `ETHSPOT`, `XTENSPOT`).
  asset: AssetName,
  /// Total held spot asset balance.
  balance: Decimal,
  /// Current oracle index price in USD.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  index_price: Option<Decimal>,
  /// Current USD notional value (`balance * index_price`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  notional_value: Option<Decimal>,
  /// Collateral haircut weight applied to this spot asset.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  contribution_factor: Option<Decimal>,
  /// USD equity contributed toward account margin.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  equity_contribution: Option<Decimal>,
  /// Spot asset quantity currently free to withdraw.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  available_to_withdraw: Option<Decimal>,
  /// Absolute PnL in USD for this spot holding.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  absolute_pnl: Option<Decimal>,
  /// Percentage PnL for this spot holding.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pnl_percentage: Option<Decimal>,
  /// Weighted average acquisition price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  average_entry_price: Option<Decimal>,
  /// Last update timestamp in Unix **seconds** (not milliseconds).
  updated_at: TimestampSec,
}

/// Active perpetual position returned by `GET /api/v1/user/positions` and WS `POSITION` pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Position {
  /// Unique position identifier.
  id: i64,
  /// Owning account identifier.
  account_id: AccountId,
  /// Perpetual market symbol.
  market: MarketName,
  /// Optional position lifecycle status string (for example, `"OPENED"` or `"CLOSED"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<Utf8Bytes>,
  /// Position direction (`LONG` or `SHORT`).
  side: PositionSide,
  /// Configured leverage for this market.
  leverage: Decimal,
  /// Current position size in base units.
  size: Decimal,
  /// Current position notional value in USD.
  value: Decimal,
  /// Average entry price.
  open_price: Decimal,
  /// Current mark price.
  mark_price: Decimal,
  /// Estimated liquidation price, if applicable.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  liquidation_price: Option<Decimal>,
  /// Margin allocated to this position.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  margin: Option<Decimal>,
  /// Unrealised PnL computed at mark price.
  unrealised_pnl: Decimal,
  /// Unrealised PnL computed at mid price, if exposed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mid_price_unrealised_pnl: Option<Decimal>,
  /// Cumulative realised PnL for this position.
  realised_pnl: Decimal,
  /// Cumulative funding fee paid for this position, if reported.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  paid_funding_fee: Option<Decimal>,
  /// Attached position-level take-profit trigger price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tp_trigger_price: Option<Decimal>,
  /// Attached position-level take-profit limit price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tp_limit_price: Option<Decimal>,
  /// Attached position-level stop-loss trigger price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sl_trigger_price: Option<Decimal>,
  /// Attached position-level stop-loss limit price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sl_limit_price: Option<Decimal>,
  /// Optional position-level take-profit price (`tpPrice`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tp_price: Option<Decimal>,
  /// Optional position-level stop-loss price (`slPrice`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sl_price: Option<Decimal>,
  /// Auto-deleveraging indicator quintile (`0..=5`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  adl: Option<u32>,
  /// Position creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Last update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Realised PnL component breakdown inside [`HistoricalPosition`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RealisedPnlBreakdown {
  /// PnL from price movement between entry and exit fills.
  trade_pnl: Decimal,
  /// Cumulative funding fees paid or received.
  funding_fees: Decimal,
  /// Fees paid on opening fills.
  open_fees: Decimal,
  /// Fees paid on closing fills.
  close_fees: Decimal,
}

/// Closed or historical perpetual position returned by `GET /api/v1/user/positions/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct HistoricalPosition {
  /// Position identifier.
  id: i64,
  /// Owning account identifier.
  account_id: AccountId,
  /// Perpetual market symbol.
  market: MarketName,
  /// Position direction (`LONG` or `SHORT`).
  side: PositionSide,
  /// Exit cause label (for example, `"TRADE"`, `"LIQUIDATION"`, `"ADL"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  exit_type: Option<Utf8Bytes>,
  /// Leverage applied to the position.
  leverage: Decimal,
  /// Closed position size in base units.
  size: Decimal,
  /// Peak size reached during the position's lifetime.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_position_size: Option<Decimal>,
  /// Average entry price.
  open_price: Decimal,
  /// Average exit price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  exit_price: Option<Decimal>,
  /// Net realised PnL.
  realised_pnl: Decimal,
  /// Optional detailed breakdown of realised PnL components.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  realised_pnl_breakdown: Option<RealisedPnlBreakdown>,
  /// Position opening timestamp in Unix milliseconds.
  created_time: TimestampMs,
  /// Position close timestamp in Unix milliseconds, if closed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  closed_time: Option<TimestampMs>,
}

/// Account funding settlement record returned by `GET /api/v1/user/funding/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingPayment {
  /// Unique funding payment identifier.
  id: i64,
  /// Account identifier.
  account_id: AccountId,
  /// Perpetual market symbol.
  market: MarketName,
  /// Position identifier settled by this payment.
  position_id: i64,
  /// Position side at settlement (`LONG` or `SHORT`).
  side: PositionSide,
  /// Position size settled.
  size: Decimal,
  /// Position notional value at funding settlement time, if reported.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  value: Option<Decimal>,
  /// Mark price used for settlement.
  mark_price: Decimal,
  /// Applied hourly funding rate.
  funding_rate: Decimal,
  /// Signed funding payment amount in USD.
  funding_fee: Decimal,
  /// Settlement timestamp in Unix milliseconds.
  paid_time: TimestampMs,
}

/// Per-market fee schedule returned by `GET /api/v1/user/fees?market=...&builderId=...`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TradingFee {
  /// Market symbol.
  market: MarketName,
  /// Account maker fee rate fraction.
  maker_fee_rate: Decimal,
  /// Account taker fee rate fraction.
  taker_fee_rate: Decimal,
  /// Dynamic maximum allowed builder fee rate when `builderId` was queried (up to `0.0012` = 12 bps).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee_rate: Option<Decimal>,
}

/// Per-market leverage configuration used by `GET` and `PATCH /api/v1/user/leverage`.
///
/// Spot markets only accept `"1"`; any other leverage value fails with `1009 ActionNotAllowed`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LeverageSetting {
  /// Market symbol.
  market: MarketName,
  /// Leverage multiplier serialized as a decimal string (for example, `"10"` or `"1"` for spot).
  leverage: Decimal,
}

/// Deposit, withdrawal, internal transfer, or faucet claim record returned by
/// `GET /api/v1/user/assetOperations`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AssetOperation {
  /// Operation identifier string (accepts both string and integer IDs on the wire).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::utf8_str_or_int")
  )]
  id: Utf8Bytes,
  /// Operation classification (`DEPOSIT`, `WITHDRAWAL`, `TRANSFER`, `CLAIM`, etc.).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  operation_type: AssetOperationType,
  /// Lifecycle status of the operation.
  status: AssetOperationStatus,
  /// Optional rejection or status reason string (`statusReason`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status_reason: Option<Utf8Bytes>,
  /// Asset amount transferred.
  amount: Decimal,
  /// Optional bridge or network fee charged.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee: Option<Decimal>,
  /// Asset symbol or numeric asset ID (accepts both `"USD"` and integer asset IDs on the wire).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::asset_name_or_id")
  )]
  asset: AssetName,
  /// Operation timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Owning account identifier.
  account_id: AccountId,
  /// Counterparty account identifier for internal transfers.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  counterparty_account_id: Option<AccountId>,
  /// On-chain transaction hash, if settled on-chain.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transaction_hash: Option<StarkFeltHex>,
  /// Optional chain identifier for cross-chain bridge operations.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chain: Option<Utf8Bytes>,
  /// Optional secondary amount for two-asset operations (for example, vault share transactions).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  amount2: Option<Decimal>,
  /// Optional secondary asset symbol or numeric ID corresponding to `amount2`.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_asset_name_or_id"
    )
  )]
  asset2: Option<AssetName>,
}

/// Maker / referral rebate statistics returned by `GET /api/v1/user/rebates/stats`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RebatesStats {
  /// Total rebates paid out to the account.
  total_paid: Decimal,
  /// Current effective maker rebate rate.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rebates_rate: Option<Decimal>,
  /// Current effective maker rebate rate on RWA markets (`rwaRebatesRate`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rwa_rebates_rate: Option<Decimal>,
  /// Current effective maker rebate rate on spot markets (`spotRebatesRate`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_rebates_rate: Option<Decimal>,
  /// Account's maker volume share (`makerShare`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_share: Option<Decimal>,
  /// Maker volume share required for the next rebate tier (`nextTierMakerShare`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_tier_maker_share: Option<Decimal>,
  /// Rebate rate for the next maker share tier (`nextTierRebateRate`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_tier_rebate_rate: Option<Decimal>,
  /// RWA market rebate rate for the next maker share tier (`nextTierRwaRebateRate`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_tier_rwa_rebate_rate: Option<Decimal>,
  /// Spot market rebate rate for the next maker share tier (`nextTierSpotRebateRate`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_tier_spot_rebate_rate: Option<Decimal>,
  /// Account's maker market share fraction.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market_share: Option<Decimal>,
  /// Eligible maker volume in USD.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_volume: Option<Decimal>,
}
