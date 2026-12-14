//! Strongly-typed Extended identifiers, nonces, and unit-explicit timestamps.

use core::{fmt, str::FromStr};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
#[cfg(any(feature = "std", feature = "alloc"))]
use smol_str::SmolStr;
use vitrina::View;

use crate::error::InvalidNonceError;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::error::{InvalidEvmAddressError, InvalidStarkFeltError};

/// Maximum nonce guaranteed to satisfy both the REST API bound (`1..=2^31`) and `u32` SDK signing.
pub const MAX_SAFE_NONCE: u32 = i32::MAX as u32;

int_id_newtype!(
  /// Exchange-assigned snowflake order identifier (`i64`).
  OrderId(i64)
);

int_id_newtype!(
  /// Extended account or sub-account identifier (`i64`).
  AccountId(i64)
);

int_id_newtype!(
  /// Extended client or partner identifier (`u64`).
  ClientId(u64)
);

int_id_newtype!(
  /// Extended Builder Program identifier (`u64`).
  BuilderId(u64)
);

int_id_newtype!(
  /// Numeric Extended asset identifier (`u64`).
  AssetId(u64)
);

int_id_newtype!(
  /// Starknet / Arc vault and collateral position identifier (`u32`, `l2Vault` / `collateralPosition`).
  VaultId(u32)
);

int_id_newtype!(
  /// Exchange-assigned trade identifier (`i64`).
  TradeId(i64)
);

int_id_newtype!(
  /// Opaque cursor returned in `pagination.cursor` (`u64`).
  ///
  /// On `GET /api/v1/info/markets` the cursor is a numeric item offset, whereas on orders, trades,
  /// and builder trades it is the last item ID. Pass the returned value back verbatim without
  /// interpreting its magnitude.
  Cursor(u64)
);

int_id_newtype!(
  /// Settlement nonce / salt (`1..=2^31 - 1` for safe cross-endpoint compatibility).
  Nonce(u32)
);

impl Nonce {
  /// Validates and constructs a [`Nonce`] within `1..=MAX_SAFE_NONCE`.
  #[inline]
  pub const fn try_new(value: u32) -> Result<Self, InvalidNonceError> {
    if value == 0 || value > MAX_SAFE_NONCE {
      Err(InvalidNonceError::new(value))
    } else {
      Ok(Self(value))
    }
  }
}

/// Unix epoch timestamp in **milliseconds** (`i64`).
///
/// Used across almost all Extended REST and WebSocket fields (including `MarketStats.nextFundingRate`,
/// which is Unix milliseconds on active perpetuals and `0` on spot/delisted markets).
/// See [`TimestampSec`] for fields encoded in Unix seconds.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct TimestampMs(i64);

impl TimestampMs {
  /// Sentinel zero timestamp (`0`), emitted for `MarketStats.nextFundingRate` on spot or delisted markets.
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampMs`] from raw Unix milliseconds.
  #[inline]
  pub const fn new(millis: i64) -> Self {
    Self(millis)
  }

  /// Returns the raw Unix milliseconds value.
  #[inline]
  pub const fn as_millis(self) -> i64 {
    self.0
  }

  /// Converts to whole Unix seconds, truncating toward zero.
  #[inline]
  pub const fn as_secs_trunc(self) -> TimestampSec {
    TimestampSec::new(self.0 / 1_000)
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampMs {
  #[inline]
  fn from(millis: i64) -> Self {
    Self(millis)
  }
}

impl From<TimestampMs> for i64 {
  #[inline]
  fn from(ts: TimestampMs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampMs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampMs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, Self::Err> {
    s.parse::<i64>().map(Self)
  }
}

/// Unix epoch timestamp in **seconds** (`i64`).
///
/// Used for `SpotBalance.updatedAt` and all SNIP-12 / Starknet settlement expiration timestamps
/// (`LimitOrderSettlement.expirationTimestamp`, `StarkTransferSettlement.expirationTimestamp`,
/// `StarkWithdrawalSettlement.expiration.seconds`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct TimestampSec(i64);

impl TimestampSec {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampSec`] from raw Unix seconds.
  #[inline]
  pub const fn new(secs: i64) -> Self {
    Self(secs)
  }

  /// Returns the raw Unix seconds value.
  #[inline]
  pub const fn as_secs(self) -> i64 {
    self.0
  }

  /// Converts to [`TimestampMs`], returning `None` on signed 64-bit overflow.
  #[inline]
  pub const fn to_millis(self) -> Option<TimestampMs> {
    match self.0.checked_mul(1_000) {
      Some(ms) => Some(TimestampMs::new(ms)),
      None => None,
    }
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampSec {
  #[inline]
  fn from(secs: i64) -> Self {
    Self(secs)
  }
}

impl From<TimestampSec> for i64 {
  #[inline]
  fn from(ts: TimestampSec) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampSec {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampSec {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, Self::Err> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Extended market symbol (for example, `BTC-USD`, `BTCSPOT-USD`, or `XTENSPOT-USD`).
  ///
  /// Never infer perpetual vs. spot or RFQ routing from symbol suffixes; branch on `Market.market_type()`
  /// and `Market.is_rfq()` instead.
  MarketName
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Extended asset symbol (for example, `USD`, `BTC`, `BTCSPOT`, or `XVS`).
  AssetName
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-assigned external order identifier (`externalId` / `id` on order placement).
  ExternalOrderId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed hexadecimal Stark field element (`r`, `s`, `starkKey`, `l2Key`, `syntheticId`,
  /// `collateralId`, `bridgeStarknetAddress`).
  StarkFeltHex
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl StarkFeltHex {
  /// Validates and constructs a [`StarkFeltHex`] (`0x` followed by 1 to 64 ASCII hex digits).
  #[inline]
  pub fn try_new(value: impl Into<SmolStr>) -> Result<Self, InvalidStarkFeltError> {
    let s = value.into();
    if Self::is_valid_str(s.as_str()) {
      Ok(Self(s))
    } else {
      Err(InvalidStarkFeltError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by 1 to 64 ASCII hexadecimal digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    !hex.is_empty() && hex.len() <= 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is valid `0x`-prefixed Stark felt hex.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed 20-byte EVM address (Arc `arcAddress`, Ethereum L1 address, or bridge contract).
  EvmAddress
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl EvmAddress {
  /// Validates and constructs an [`EvmAddress`] (`0x` followed by exactly 40 ASCII hex digits).
  #[inline]
  pub fn try_new(value: impl Into<SmolStr>) -> Result<Self, InvalidEvmAddressError> {
    let s = value.into();
    if Self::is_valid_str(s.as_str()) {
      Ok(Self(s))
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by exactly 40 ASCII hexadecimal digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    hex.len() == 40 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is a valid 20-byte `0x`-prefixed EVM address.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}
