//! Error codes, uniform REST response envelopes, pagination, and parse/validation errors.

use core::fmt;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::enums::ApiStatus;
use crate::{decimal::Decimal, ids::Cursor};

/// Transparent numeric Extended API error code (`i32`).
///
/// Matches every documented HTTP and business error code via associated constants while accepting
/// unknown future codes without failing deserialization.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct ErrorCode(i32);

impl ErrorCode {
  // HTTP / General
  /// HTTP 400 Bad Request (`400`).
  pub const BAD_REQUEST: Self = Self(400);
  /// HTTP 401 Unauthorized (`401`).
  pub const UNAUTHORIZED: Self = Self(401);
  /// HTTP 403 Forbidden (`403`).
  pub const FORBIDDEN: Self = Self(403);
  /// HTTP 404 Not Found (`404`).
  pub const NOT_FOUND: Self = Self(404);
  /// HTTP 422 Unprocessable Entity (`422`).
  pub const UNPROCESSABLE_ENTITY: Self = Self(422);
  /// HTTP 429 Rate Limited (`429`).
  pub const RATE_LIMITED: Self = Self(429);
  /// HTTP 451 Unavailable For Legal Reasons (`451`).
  pub const UNAVAILABLE_FOR_LEGAL_REASONS: Self = Self(451);
  /// HTTP 500 Internal Server Error (`500`).
  pub const INTERNAL_SERVER_ERROR: Self = Self(500);

  // Market / Asset / Account (1000..=1017)
  /// Generic or unknown server error (`1000`).
  pub const UNKNOWN_ERROR: Self = Self(1000);
  /// Unknown or invalid market symbol (`1001`).
  pub const INVALID_MARKET: Self = Self(1001);
  /// Unknown or invalid asset symbol (`1002`).
  pub const INVALID_ASSET: Self = Self(1002);
  /// Unknown or invalid account (`1003`).
  pub const INVALID_ACCOUNT: Self = Self(1003);
  /// Invalid request parameter (`1004`).
  pub const INVALID_PARAMETER: Self = Self(1004);
  /// Missing required request parameter (`1005`).
  pub const MISSING_PARAMETER: Self = Self(1005);
  /// Invalid time interval parameter (`1006`, e.g., `P1H` on open-interests).
  pub const INVALID_INTERVAL: Self = Self(1006);
  /// Market is disabled (`1007`).
  pub const MARKET_DISABLED: Self = Self(1007);
  /// Market is delisted (`1008`).
  pub const MARKET_DELISTED: Self = Self(1008);
  /// Action not allowed (`1009`, e.g., RFQ order sent to CLOB route, or spot leverage != 1).
  pub const ACTION_NOT_ALLOWED: Self = Self(1009);
  /// Account is disabled (`1010`).
  pub const ACCOUNT_DISABLED: Self = Self(1010);
  /// Account is frozen (`1011`).
  pub const ACCOUNT_FROZEN: Self = Self(1011);
  /// Insufficient balance or collateral (`1012`).
  pub const INSUFFICIENT_BALANCE: Self = Self(1012);
  /// Market is in post-only mode (`1013`).
  pub const MARKET_POST_ONLY: Self = Self(1013);
  /// Market is in reduce-only mode (`1014`).
  pub const MARKET_REDUCE_ONLY: Self = Self(1014);
  /// Market trading is off (`1015`).
  pub const MARKET_TRADING_OFF: Self = Self(1015);
  /// Market is temporarily paused (`1016`).
  pub const MARKET_PAUSED: Self = Self(1016);
  /// Prelisted market is not yet tradable (`1017`).
  pub const MARKET_NOT_YET_TRADABLE: Self = Self(1017);

  // Leverage (1049, 1050, 10501, 1052..=1054)
  /// Invalid leverage value (`1049`).
  pub const INVALID_LEVERAGE: Self = Self(1049);
  /// Requested leverage exceeds market maximum (`1050`).
  pub const LEVERAGE_TOO_HIGH: Self = Self(1050);
  /// Invalid leverage because maximum position value would be exceeded (`10501`).
  pub const INVALID_LEVERAGE_MAX_POSITION_VALUE_EXCEEDED: Self = Self(10501);
  /// Leverage update not allowed (`1052`).
  pub const LEVERAGE_UPDATE_NOT_ALLOWED: Self = Self(1052);
  /// Insufficient margin for requested leverage change (`1053`).
  pub const LEVERAGE_INSUFFICIENT_MARGIN: Self = Self(1053);
  /// Requested leverage is below the allowed minimum (`1054`).
  pub const LEVERAGE_BELOW_MINIMUM: Self = Self(1054);

  // Starknet Signatures (1100..=1103)
  /// Invalid Stark public key (`1100`).
  pub const INVALID_STARKEX_PUBLIC_KEY: Self = Self(1100);
  /// Invalid Stark-curve ECDSA signature (`1101`).
  pub const INVALID_STARKEX_SIGNATURE: Self = Self(1101);
  /// Invalid Stark vault / collateral position ID (`1102`).
  pub const INVALID_STARKEX_VAULT: Self = Self(1102);
  /// Required Stark settlement payload is missing (`1103`).
  pub const MISSING_STARK_SETTLEMENT: Self = Self(1103);

  // Orders (1120..=1148, 1150..=1152, 1156, 1157)
  /// Order not found (`1120`).
  pub const ORDER_NOT_FOUND: Self = Self(1120);
  /// Invalid order quantity (`1121`).
  pub const INVALID_ORDER_QTY: Self = Self(1121);
  /// Invalid order price (`1122`).
  pub const INVALID_ORDER_PRICE: Self = Self(1122);
  /// Invalid order notional value (`1123`).
  pub const INVALID_ORDER_VALUE: Self = Self(1123);
  /// Invalid order expiry timestamp (`1124`).
  pub const INVALID_ORDER_EXPIRY: Self = Self(1124);
  /// Invalid order fee (`1125`).
  pub const INVALID_ORDER_FEE: Self = Self(1125);
  /// Invalid order nonce (`1126`).
  pub const INVALID_ORDER_NONCE: Self = Self(1126);
  /// Invalid order type (`1127`).
  pub const INVALID_ORDER_TYPE: Self = Self(1127);
  /// Invalid time-in-force (`1128`).
  pub const INVALID_TIME_IN_FORCE: Self = Self(1128);
  /// Post-only order would cross the order book (`1129`).
  pub const POST_ONLY_FAILED: Self = Self(1129);
  /// Reduce-only order cannot reduce the position (`1130`).
  pub const REDUCE_ONLY_FAILED: Self = Self(1130);
  /// Order rejected by self-trade protection (`1131`).
  pub const SELF_TRADE_PROTECTION: Self = Self(1131);
  /// Conflicting take-profit / stop-loss order (`1132`).
  pub const TPSL_CONFLICT: Self = Self(1132);
  /// Invalid trigger price (`1133`).
  pub const INVALID_TRIGGER_PRICE: Self = Self(1133);
  /// Maximum open orders limit exceeded (`1134`).
  pub const MAX_OPEN_ORDERS_EXCEEDED: Self = Self(1134);
  /// Duplicate client external order ID (`1141`).
  pub const DUPLICATE_EXTERNAL_ORDER_ID: Self = Self(1141);
  /// Order was already cancelled (`1142`).
  pub const ORDER_ALREADY_CANCELLED: Self = Self(1142);
  /// Order was already completely filled (`1143`).
  pub const ORDER_ALREADY_FILLED: Self = Self(1143);
  /// Previous order specified by `cancelId` was not found (`1144`).
  pub const PREV_ORDER_NOT_FOUND: Self = Self(1144);
  /// Previous order specified by `cancelId` was already triggered (`1145`).
  pub const PREV_ORDER_TRIGGERED: Self = Self(1145);
  /// Previous order conflict during cancel-replace (`1146`).
  pub const PREV_ORDER_CONFLICT: Self = Self(1146);
  /// Mass-cancel request omitted all filter criteria (`1147`).
  pub const MASS_CANCEL_EMPTY_FILTER: Self = Self(1147);
  /// Invalid dead-man's-switch countdown value (`1148`).
  pub const INVALID_DEAD_MANS_SWITCH: Self = Self(1148);
  /// Unknown or unregistered `builderId` (`1150`).
  pub const BUILDER_ID_IS_NOT_VALID: Self = Self(1150);
  /// Invalid `builderFee` value (`1151`).
  pub const INVALID_BUILDER_FEE: Self = Self(1151);
  /// `builderFee` exceeds the dynamic builder fee cap (`1152`).
  pub const BUILDER_FEE_EXCEEDS_MAX: Self = Self(1152);
  /// Market is currently outside reference trading hours (`1156`).
  pub const OFF_HOURS_MARKET: Self = Self(1156);
  /// `TOB` time-in-force requires a post-only limit order (`1157`).
  pub const TOB_ORDER_MUST_BE_LIMIT_POST_ONLY: Self = Self(1157);

  // Spot & RFQ (1153..=1155, 1158..=1160)
  /// Invalid RFQ order parameters (`1153`).
  pub const RFQ_ORDER_INVALID: Self = Self(1153);
  /// RFQ start price out of acceptable range (`1154`).
  pub const RFQ_PRICE_OUT_OF_RANGE: Self = Self(1154);
  /// RFQ order creation rate limit (`60 req/min`) exceeded (`1155`).
  pub const RFQ_RATE_LIMITED: Self = Self(1155);
  /// Time-in-force is not supported for RFQ markets (`1158`).
  pub const TIME_IN_FORCE_NOT_SUPPORTED_FOR_RFQ_MARKET: Self = Self(1158);
  /// Spot trading is not permitted in the caller's region (`1159`, HTTP 451).
  pub const SPOT_TRADING_NOT_ALLOWED_IN_REGION: Self = Self(1159);
  /// Account has not accepted Spot trading terms (`1160`).
  pub const SPOT_TERMS_NOT_ACCEPTED: Self = Self(1160);

  // Account / Withdrawals / Transfers / Referrals / Migration / Chains / System
  /// Maximum sub-accounts per wallet reached (`1200`).
  pub const ACCOUNT_LIMIT_REACHED: Self = Self(1200);
  /// Maximum 100 active API keys per account exceeded (`1210`).
  pub const MAX_API_KEYS_EXCEEDED: Self = Self(1210);
  /// Invalid transfer parameters (`1500`).
  pub const TRANSFER_INVALID: Self = Self(1500);
  /// Invalid withdrawal parameters (`1600`).
  pub const WITHDRAWAL_INVALID: Self = Self(1600);
  /// Withdrawal settlement expiration is below the 14-day minimum (`1604`).
  pub const WITHDRAWAL_EXPIRATION_TOO_SHORT: Self = Self(1604);
  /// Withdrawal amount exceeds configured limits (`1633`).
  pub const WITHDRAWAL_LIMIT_EXCEEDED: Self = Self(1633);
  /// Bridge quote expired before commitment (`1650`).
  pub const BRIDGE_QUOTE_EXPIRED: Self = Self(1650);
  /// General referral error (`1700`).
  pub const REFERRAL_ERROR: Self = Self(1700);
  /// Referral code not found (`1705`).
  pub const REFERRAL_CODE_NOT_FOUND: Self = Self(1705);
  /// Target chain is not supported (`1800`).
  pub const CHAIN_NOT_SUPPORTED: Self = Self(1800);
  /// Bridge is currently disabled (`1804`).
  pub const BRIDGE_DISABLED: Self = Self(1804);
  /// Exchange is undergoing maintenance (`1900`).
  pub const SYSTEM_MAINTENANCE: Self = Self(1900);
  /// Requested feature is temporarily disabled (`1901`).
  pub const FEATURE_DISABLED: Self = Self(1901);
  /// Matching engine or API gateway is overloaded (`1950`, HTTP 429).
  pub const SYSTEM_OVERLOADED: Self = Self(1950);
  /// Transfer recipient account not found (`2100`).
  pub const TRANSFER_RECIPIENT_NOT_FOUND: Self = Self(2100);
  /// Account migration in progress (`50008`).
  pub const MIGRATION_IN_PROGRESS: Self = Self(50008);

  /// Creates an [`ErrorCode`] from its raw numeric code.
  #[inline]
  pub const fn new(code: i32) -> Self {
    Self(code)
  }

  /// Returns the raw numeric error code.
  #[inline]
  pub const fn get(self) -> i32 {
    self.0
  }

  /// Returns `true` if this error represents rate limiting or overload (`429`, `1155`, or `1950`).
  #[inline]
  pub const fn is_rate_limit(self) -> bool {
    matches!(self.0, 429 | 1155 | 1950)
  }

  /// Returns `true` if this error indicates an authentication or Stark signature rejection.
  #[inline]
  pub const fn is_auth_error(self) -> bool {
    matches!(self.0, 401 | 403 | 1100..=1103)
  }
}

impl From<i32> for ErrorCode {
  #[inline]
  fn from(code: i32) -> Self {
    Self(code)
  }
}

impl From<ErrorCode> for i32 {
  #[inline]
  fn from(code: ErrorCode) -> Self {
    code.0
  }
}

impl fmt::Display for ErrorCode {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

/// Cursor pagination metadata returned alongside paginated REST responses.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Pagination {
  /// Opaque cursor to pass on the next page request, if another page may exist.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
  /// Number of items returned in this page.
  count: u64,
}

/// Empty payload placeholder for void REST mutations (`PATCH /user/leverage`, `DELETE /user/order`,
/// `POST /user/order/massCancel`, `POST /user/deadmanswitch`).
///
/// Accepts `null`, `{}`, or unit on deserialization and serializes as `{}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct Empty;

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for Empty {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let map = serializer.serialize_map(Some(0))?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for Empty {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EmptyVisitor;

      impl<'de> Visitor<'de> for EmptyVisitor {
        type Value = Empty;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("null or an empty JSON object")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          #[cfg(feature = "strict-serde")]
          {
            struct RejectKey;

            impl Visitor<'_> for RejectKey {
              type Value = ();

              fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("no fields")
              }

              fn visit_str<E: DeError>(self, key: &str) -> Result<(), E> {
                Err(E::unknown_field(key, &[]))
              }
            }

            struct RejectKeySeed;

            impl<'de> serde::de::DeserializeSeed<'de> for RejectKeySeed {
              type Value = ();

              fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
                deserializer.deserialize_str(RejectKey)
              }
            }

            if map.next_key_seed(RejectKeySeed)?.is_some() {
              return Err(A::Error::custom("unexpected field in empty object"));
            }
          }
          #[cfg(not(feature = "strict-serde"))]
          while map
            .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
            .is_some()
          {}
          Ok(Empty)
        }
      }

      deserializer.deserialize_any(EmptyVisitor)
    }
  }
};

/// Error payload returned inside an Extended REST envelope when `status` is `"ERROR"`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("Extended API error {code}: {message}")]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiError {
  /// Numeric Extended error code.
  code: ErrorCode,
  /// Human-readable server error message.
  #[view(new(into), get(const = false))]
  message: Utf8Bytes,
  /// Optional server debug detail string.
  #[view(default, get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  debug_info: Option<Utf8Bytes>,
}

/// Uniform Extended REST response envelope (`{"status": "OK" | "ERROR", "data"?, "error"?, "pagination"?}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiResponse<T> {
  /// Envelope status (`"OK"` or `"ERROR"`).
  status: ApiStatus,
  /// Response payload (present on `"OK"` data routes; omitted on `"ERROR"` or void mutations).
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
  /// Structured error object (present when `status` is `"ERROR"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<ApiError>,
  /// Cursor pagination metadata (present on paginated endpoints when requested).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pagination: Option<Pagination>,
}

/// Alias for [`ApiResponse`] matching the Layer 0 design specification naming.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub type ResponseEnvelope<T> = ApiResponse<T>;

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> ApiResponse<T> {
  /// Constructs a successful response envelope containing `data`.
  #[inline]
  pub const fn ok(data: T) -> Self {
    Self {
      status: ApiStatus::Ok,
      data: Some(data),
      error: None,
      pagination: None,
    }
  }

  /// Constructs a successful response envelope containing `data` and `pagination`.
  #[inline]
  pub const fn ok_paginated(data: T, pagination: Pagination) -> Self {
    Self {
      status: ApiStatus::Ok,
      data: Some(data),
      error: None,
      pagination: Some(pagination),
    }
  }

  /// Constructs an error response envelope.
  #[inline]
  pub const fn err(error: ApiError) -> Self {
    Self {
      status: ApiStatus::Error,
      data: None,
      error: Some(error),
      pagination: None,
    }
  }

  /// Returns `true` if `status` is [`ApiStatus::Ok`].
  #[inline]
  pub const fn is_ok(&self) -> bool {
    self.status.is_ok()
  }

  /// Returns `true` if `status` is [`ApiStatus::Error`].
  #[inline]
  pub const fn is_error(&self) -> bool {
    self.status.is_error()
  }

  /// Converts the envelope into `Ok(data)` when `status == OK` and `data` is present, or
  /// [`EnvelopeError`] otherwise.
  #[inline]
  pub fn into_data(self) -> Result<T, EnvelopeError> {
    match self.status {
      ApiStatus::Ok => self.data.ok_or(EnvelopeError::MissingData),
      ApiStatus::Error => match self.error {
        Some(err) => Err(EnvelopeError::Api(err)),
        None => Err(EnvelopeError::UnexpectedErrorStatus),
      },
    }
  }

  /// Converts the envelope into `Ok(Option<T>)` on `OK` (supporting void mutations) or
  /// [`EnvelopeError`] on `ERROR`.
  #[inline]
  pub fn into_optional_data(self) -> Result<Option<T>, EnvelopeError> {
    match self.status {
      ApiStatus::Ok => Ok(self.data),
      ApiStatus::Error => match self.error {
        Some(err) => Err(EnvelopeError::Api(err)),
        None => Err(EnvelopeError::UnexpectedErrorStatus),
      },
    }
  }

  /// Decomposes the envelope into `(status, data, error, pagination)`.
  #[inline]
  pub fn into_parts(self) -> (ApiStatus, Option<T>, Option<ApiError>, Option<Pagination>) {
    (self.status, self.data, self.error, self.pagination)
  }
}

/// Error returned when extracting typed data from an [`ApiResponse`] envelope.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum EnvelopeError {
  /// The server returned `status: "ERROR"` with a structured [`ApiError`].
  #[error(transparent)]
  Api(#[from] ApiError),
  /// The server returned `status: "OK"` without a `data` payload where one was required.
  #[error("Extended API returned status OK with no data payload")]
  MissingData,
  /// The server returned `status: "ERROR"` without an `error` object.
  #[error("Extended API returned status ERROR with no error payload")]
  UnexpectedErrorStatus,
}

/// Error returned when parsing a [`Decimal`] fails.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("invalid decimal value: {0}")]
pub struct ParseDecimalError(rust_decimal::Error);

impl ParseDecimalError {
  #[inline]
  pub(crate) const fn new(inner: rust_decimal::Error) -> Self {
    Self(inner)
  }
}

/// Error returned when parsing a closed enumeration from a wire string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid value for {expected}")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct ParseEnumError {
  /// Name of the target enumeration type.
  expected: &'static str,
}

impl ParseEnumError {
  /// Creates a [`ParseEnumError`] naming the expected enum type.
  #[inline]
  pub const fn new(expected: &'static str) -> Self {
    Self { expected }
  }
}

/// Error returned when constructing a [`Nonce`](crate::ids::Nonce) outside `1..=MAX_SAFE_NONCE`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid settlement nonce {value}: must be in 1..=2147483647")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidNonceError {
  /// The rejected raw nonce value.
  value: u32,
}

impl InvalidNonceError {
  /// Creates an [`InvalidNonceError`] for `value`.
  #[inline]
  pub const fn new(value: u32) -> Self {
    Self { value }
  }
}

/// Error returned when a builder fee rate is negative or exceeds the configured cap.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid builder fee {fee}: must be between 0 and {max}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct InvalidBuilderFeeError {
  /// The rejected builder fee rate.
  fee: Decimal,
  /// The maximum allowed builder fee rate.
  max: Decimal,
}

/// Error returned when parsing or validating an EVM address string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid EVM address: expected 0x prefix followed by 40 hex digits")]
#[view(view = copy)]
pub struct InvalidEvmAddressError;

impl InvalidEvmAddressError {
  /// Creates a new [`InvalidEvmAddressError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when parsing or validating a Stark felt hexadecimal string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid Stark felt hex: expected 0x prefix followed by 1..=64 hex digits")]
#[view(view = copy)]
pub struct InvalidStarkFeltError;

impl InvalidStarkFeltError {
  /// Creates a new [`InvalidStarkFeltError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}
