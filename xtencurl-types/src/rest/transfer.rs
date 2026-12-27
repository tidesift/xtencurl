//! Sub-account transfers, Starknet/Arc withdrawals, bridge configuration/quotes, and
//! deposit/withdrawal status updates.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{DepositStatus, WithdrawalStatus},
  ids::{
    AccountId, AssetId, AssetName, EvmAddress, Nonce, StarkFeltHex, TimestampMs, TimestampSec,
    VaultId,
  },
  rest::order::StarkSignature,
};

/// SNIP-12 `TransferArgs` Stark settlement payload attached to [`TransferRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "SNIP-12 TransferArgs settlement wire payload has 9 required fields"
      )
    )
  ),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StarkTransferSettlement {
  /// Transfer amount in scaled collateral integer units.
  amount: u64,
  /// Stark felt identifier of the transferred collateral asset.
  asset_id: StarkFeltHex,
  /// Settlement expiration timestamp in Unix **seconds** (21-day buffer).
  expiration_timestamp: TimestampSec,
  /// Settlement nonce / salt.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::nonce_as_int"))]
  nonce: Nonce,
  /// Receiving vault / position ID.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_int")
  )]
  receiver_position_id: VaultId,
  /// Receiver's Stark public key.
  receiver_public_key: StarkFeltHex,
  /// Sender's vault / position ID.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_int")
  )]
  sender_position_id: VaultId,
  /// Sender's Stark public key.
  sender_public_key: StarkFeltHex,
  /// Stark-curve ECDSA signature over the SNIP-12 `TransferArgs` hash.
  signature: StarkSignature,
}

/// Request payload for `POST /api/v1/user/transfer`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferRequest {
  /// Source Stark vault / position ID.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_int")
  )]
  from_vault: VaultId,
  /// Source Extended account ID.
  from_account: AccountId,
  /// Destination Stark vault / position ID.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_int")
  )]
  to_vault: VaultId,
  /// Destination Extended account ID.
  to_account: AccountId,
  /// Human-readable decimal transfer amount.
  amount: Decimal,
  /// Asset symbol being transferred (for example, `"USD"`).
  transferred_asset: AssetName,
  /// Signed SNIP-12 transfer settlement payload.
  settlement: StarkTransferSettlement,
}

/// Response payload returned by `POST /api/v1/user/transfer`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferResponse {
  /// Whether the submitted Stark transfer signature verified cleanly.
  valid_signature: bool,
  /// Optional transfer operation identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<i64>,
}

/// Expiration wrapper `{ "seconds": <Unix sec> }` inside [`StarkWithdrawalSettlement`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StarkWithdrawalExpiration {
  /// Expiration timestamp in Unix **seconds** (minimum 14 days; 15-day buffer recommended).
  seconds: TimestampSec,
}

/// SNIP-12 `WithdrawArgs` Stark settlement payload attached to [`WithdrawalRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StarkWithdrawalSettlement {
  /// Recipient Starknet/Arc contract address felt (`0x`-prefixed hex).
  recipient: StarkFeltHex,
  /// Source vault / position ID.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::vault_id_as_int")
  )]
  position_id: VaultId,
  /// Collateral asset Stark felt identifier.
  collateral_id: StarkFeltHex,
  /// Withdrawal amount in scaled collateral integer units.
  amount: u64,
  /// Expiration object encoding Unix seconds (`{"seconds": ...}`).
  expiration: StarkWithdrawalExpiration,
  /// Settlement salt / nonce.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::nonce_as_int"))]
  salt: Nonce,
  /// Stark-curve ECDSA signature over the SNIP-12 `WithdrawArgs` hash.
  signature: StarkSignature,
}

/// Request payload for `POST /api/v1/user/withdrawal`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawalRequest {
  /// Source account identifier.
  account_id: AccountId,
  /// Human-readable decimal withdrawal amount.
  amount: Decimal,
  /// Signed SNIP-12 withdrawal settlement payload.
  settlement: StarkWithdrawalSettlement,
  /// Optional user description.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  description: Option<Utf8Bytes>,
  /// Optional destination bridge chain identifier.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chain_id: Option<Utf8Bytes>,
  /// Optional committed bridge quote ID.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote_id: Option<Utf8Bytes>,
  /// Optional asset symbol being withdrawn.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  asset: Option<AssetName>,
}

/// Response payload returned by `POST /api/v1/user/withdrawal`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct WithdrawalResponse {
  /// Assigned withdrawal identifier.
  id: i64,
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for WithdrawalResponse {
  fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    #[derive(Deserialize)]
    #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
    struct WithdrawalObject {
      id: i64,
    }

    struct WithdrawalVisitor;

    impl<'de> serde::de::Visitor<'de> for WithdrawalVisitor {
      type Value = WithdrawalResponse;

      fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("a signed withdrawal identifier or an object with an id")
      }

      fn visit_i64<E: serde::de::Error>(self, id: i64) -> Result<Self::Value, E> {
        Ok(WithdrawalResponse { id })
      }

      fn visit_u64<E: serde::de::Error>(self, id: u64) -> Result<Self::Value, E> {
        i64::try_from(id)
          .map(|id| WithdrawalResponse { id })
          .map_err(|_| E::custom("withdrawal identifier exceeds the i64 range"))
      }

      fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        WithdrawalObject::deserialize(serde::de::value::MapAccessDeserializer::new(map))
          .map(|value| WithdrawalResponse { id: value.id })
      }
    }

    deserializer.deserialize_any(WithdrawalVisitor)
  }
}

/// Supported EVM bridge chain entry inside [`BridgeConfig`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BridgeChainConfig {
  /// Chain name or identifier (for example, `"ARB"`, `"BASE"`, `"ETH"`, `"ARC"`).
  #[view(get(const = false))]
  chain: Utf8Bytes,
  /// On-chain bridge contract address on `chain`.
  contract_address: EvmAddress,
}

/// Bridge configuration returned by `GET /api/v1/user/bridge/config`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BridgeConfig {
  /// Supported bridge chains and their contract addresses.
  #[view(get(const = false))]
  chains: ThinVec<BridgeChainConfig>,
}

/// Bridge quote returned by `GET /api/v1/user/bridge/quote` and committed via
/// `POST /api/v1/user/bridge/quote?id=...`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BridgeQuote {
  /// Quote identifier to commit before submitting the withdrawal.
  #[view(get(const = false))]
  id: Utf8Bytes,
  /// Bridge fee in collateral units.
  fee: Decimal,
  /// Optional quote expiration timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expires_at: Option<TimestampMs>,
}

/// Account deposit status push delivered on WebSocket v1 `DEPOSIT` and WS v2 `ACCOUNT.DEPOSIT`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepositStatusUpdate {
  /// Deposit identifier string (empty when omitted by compact WS stream payloads).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::utf8_str_or_int")
  )]
  id: Utf8Bytes,
  /// Credited account identifier (`0` when omitted by compact WS stream payloads).
  #[cfg_attr(feature = "serde", serde(default))]
  account_id: AccountId,
  /// Optional numeric Extended asset identifier (`assetId` on compact WS stream payloads).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  asset_id: Option<AssetId>,
  /// Deposited asset symbol (empty when omitted by compact WS stream payloads).
  #[cfg_attr(feature = "serde", serde(default))]
  asset: AssetName,
  /// Deposited amount.
  amount: Decimal,
  /// Current deposit lifecycle status (`CREATED`, `PROCESSED`, `REJECTED`).
  status: DepositStatus,
  /// Update timestamp in Unix **milliseconds**.
  #[cfg_attr(feature = "serde", serde(default))]
  timestamp: TimestampMs,
  /// Optional on-chain transaction hash.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transaction_hash: Option<StarkFeltHex>,
  /// Whether this deposit was created as part of an account or chain migration (`isMigration`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_migration: Option<bool>,
}

/// Account withdrawal status push delivered on WebSocket v1 `WITHDRAWAL` and WS v2
/// `ACCOUNT.WITHDRAWAL`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawalStatusUpdate {
  /// Withdrawal identifier string (accepts both string and integer IDs on the wire).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::utf8_str_or_int")
  )]
  id: Utf8Bytes,
  /// Debited account identifier (`0` when omitted by compact WS stream payloads).
  #[cfg_attr(feature = "serde", serde(default))]
  account_id: AccountId,
  /// Optional numeric Extended asset identifier (`assetId` on compact WS stream payloads).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  asset_id: Option<AssetId>,
  /// Withdrawn asset symbol (empty when omitted by compact WS stream payloads).
  #[cfg_attr(feature = "serde", serde(default))]
  asset: AssetName,
  /// Withdrawn amount.
  amount: Decimal,
  /// Optional withdrawal fee charged.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee: Option<Decimal>,
  /// Current withdrawal lifecycle status.
  status: WithdrawalStatus,
  /// Optional rejection or status reason string (`reason`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reason: Option<Utf8Bytes>,
  /// Update timestamp in Unix **milliseconds** (`0` when omitted by compact WS stream payloads).
  #[cfg_attr(feature = "serde", serde(default))]
  timestamp: TimestampMs,
  /// Optional on-chain transaction hash.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transaction_hash: Option<StarkFeltHex>,
}
