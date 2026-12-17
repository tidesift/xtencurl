//! Transport-blind authentication credentials and zero-crypto two-phase settlement signing boundaries.
//!
//! `xtencurl-proto` intentionally contains no cryptographic primitives or key storage. Callers
//! supply `X-Api-Key` credentials via [`ApiKey`] / [`ApiKeySource`] and attach Starknet SNIP-12
//! settlement signatures via [`SettlementSigner`] (implemented by an external or audited signing
//! layer).

use core::fmt;

use vitrina::View;
use xtencurl_types::{
  Decimal, MarketName, Nonce, Side, StarkFeltHex, TimestampMs, TimestampSec, Utf8Bytes, VaultId,
  rest::{
    order::StarkSettlement,
    transfer::{StarkTransferSettlement, StarkWithdrawalSettlement},
  },
};

use crate::{error::EncodeError, network::Network};

/// Validated Extended API key passed in the `X-Api-Key` HTTP/WebSocket v1 header or WebSocket v2
/// private subscription `params.apiKey`.
///
/// Its `Debug` implementation always redacts the secret value so credentials are never printed
/// to logs or traces.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ApiKey(Utf8Bytes);

impl ApiKey {
  /// Validates and wraps a raw Extended API key string.
  ///
  /// Rejects empty strings and values containing ASCII whitespace or control characters.
  #[inline]
  pub fn try_new(raw: impl Into<Utf8Bytes>) -> Result<Self, EncodeError> {
    let raw = raw.into();
    let s = raw.as_str();
    if s.is_empty()
      || s
        .bytes()
        .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
      return Err(EncodeError::InvalidParameter(
        "API key must be non-empty and contain no whitespace or control characters",
      ));
    }
    Ok(Self(raw))
  }

  /// Returns the raw API key string slice for transport header or WS payload attachment.
  #[inline]
  pub fn as_str(&self) -> &str {
    self.0.as_str()
  }

  /// Returns a cloned [`Utf8Bytes`] copy of the API key.
  #[inline]
  pub fn to_utf8_bytes(&self) -> Utf8Bytes {
    self.0.clone()
  }
}

impl fmt::Debug for ApiKey {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_tuple("ApiKey").field(&"[REDACTED]").finish()
  }
}

/// Synchronous, transport-blind source of an Extended [`ApiKey`].
pub trait ApiKeySource {
  /// Returns the active [`ApiKey`], if configured.
  fn api_key(&self) -> Option<&ApiKey>;
}

impl ApiKeySource for ApiKey {
  #[inline]
  fn api_key(&self) -> Option<&ApiKey> {
    Some(self)
  }
}

impl ApiKeySource for &ApiKey {
  #[inline]
  fn api_key(&self) -> Option<&ApiKey> {
    Some(self)
  }
}

impl ApiKeySource for Option<ApiKey> {
  #[inline]
  fn api_key(&self) -> Option<&ApiKey> {
    self.as_ref()
  }
}

impl ApiKeySource for () {
  #[inline]
  fn api_key(&self) -> Option<&ApiKey> {
    None
  }
}

/// Unsigned Extended order parameters handed to a [`SettlementSigner`] to produce a
/// [`StarkSettlement`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "Extended SNIP-12 order settlement requires 9 distinct protocol parameters"
      )
    )
  ),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct OrderSettlementInput {
  /// Target network selecting the SNIP-12 signing domain (`SN_MAIN` vs `SN_SEPOLIA`).
  network: Network,
  /// Target market symbol.
  market: MarketName,
  /// Order direction (`BUY` or `SELL`).
  side: Side,
  /// Order quantity in base units.
  qty: Decimal,
  /// Order limit or worst-acceptable execution price.
  price: Decimal,
  /// Account base fee rate fraction (excluding builder fee).
  base_fee_rate: Decimal,
  /// Optional Extended Builder Program fee rate fraction (`builderFee`).
  #[view(option, default(value = None))]
  builder_fee: Option<Decimal>,
  /// Order expiration timestamp in Unix milliseconds.
  expiry_epoch_millis: TimestampMs,
  /// Order settlement salt / nonce (`1..=MAX_SAFE_NONCE`).
  nonce: Nonce,
  /// Account collateral vault / position ID (`l2Vault`).
  vault_id: VaultId,
}

impl OrderSettlementInput {
  /// Computes the total signed fee rate (`base_fee_rate + builder_fee.unwrap_or(0)`), as
  /// required by Extended's Builder Program settlement rule.
  #[inline]
  pub fn effective_fee_rate(&self) -> Option<Decimal> {
    match self.builder_fee {
      Some(builder_fee) => self.base_fee_rate.checked_add(builder_fee),
      None => Some(self.base_fee_rate),
    }
  }
}

/// Unsigned Extended sub-account transfer parameters handed to a [`SettlementSigner`] to produce
/// a [`StarkTransferSettlement`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "Extended SNIP-12 transfer settlement requires 9 distinct protocol parameters"
      )
    )
  ),
  get(const, attrs(inline))
)]
pub struct TransferSettlementInput {
  /// Target network selecting the SNIP-12 signing domain.
  network: Network,
  /// Scaled integer collateral amount (`amount * collateral_resolution`).
  amount_scaled: u64,
  /// Collateral asset Stark felt identifier.
  asset_id: StarkFeltHex,
  /// Source vault / position ID.
  sender_position_id: VaultId,
  /// Sender Stark public key.
  sender_public_key: StarkFeltHex,
  /// Destination vault / position ID.
  receiver_position_id: VaultId,
  /// Receiver Stark public key.
  receiver_public_key: StarkFeltHex,
  /// Transfer settlement expiration in Unix seconds (21-day buffer).
  expiration_timestamp: TimestampSec,
  /// Settlement nonce (`1..=MAX_SAFE_NONCE`).
  nonce: Nonce,
}

/// Unsigned Extended withdrawal parameters handed to a [`SettlementSigner`] to produce a
/// [`StarkWithdrawalSettlement`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WithdrawalSettlementInput {
  /// Target network selecting the SNIP-12 signing domain.
  network: Network,
  /// Recipient Starknet/Arc contract address felt (`0x`-prefixed hex).
  recipient: StarkFeltHex,
  /// Source vault / position ID.
  position_id: VaultId,
  /// Collateral asset Stark felt identifier.
  collateral_id: StarkFeltHex,
  /// Scaled integer collateral amount (`amount * collateral_resolution`).
  amount_scaled: u64,
  /// Withdrawal settlement expiration in Unix seconds (minimum 14 days; 15-day buffer recommended).
  expiration_timestamp: TimestampSec,
  /// Settlement salt / nonce (`1..=MAX_SAFE_NONCE`).
  salt: Nonce,
}

/// Two-phase, transport-blind boundary for attaching Starknet SNIP-12 settlement signatures.
///
/// Implementations live outside `xtencurl-proto` (for example, in an audited signing crate,
/// hardware module, or remote signing daemon) so the protocol layer remains free of cryptographic
/// dependencies and secret key material.
pub trait SettlementSigner {
  /// Signer-specific error returned if settlement signature generation fails.
  type Error;

  /// Produces a signed [`StarkSettlement`] for an order or TP/SL trigger leg.
  fn sign_order(&self, input: &OrderSettlementInput) -> Result<StarkSettlement, Self::Error>;

  /// Produces a signed [`StarkTransferSettlement`] for an internal sub-account transfer.
  fn sign_transfer(
    &self,
    input: &TransferSettlementInput,
  ) -> Result<StarkTransferSettlement, Self::Error>;

  /// Produces a signed [`StarkWithdrawalSettlement`] for an on-chain or bridge withdrawal.
  fn sign_withdrawal(
    &self,
    input: &WithdrawalSettlementInput,
  ) -> Result<StarkWithdrawalSettlement, Self::Error>;
}
