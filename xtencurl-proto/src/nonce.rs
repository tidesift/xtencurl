//! Deterministic settlement nonce generation and Extended expiration buffer calculations.

use vitrina::View;
use xtencurl_types::ids::{MAX_SAFE_NONCE, Nonce, TimestampMs, TimestampSec};

/// Required 14-day settlement expiration buffer added to order expiry timestamps (1,209,600 s).
pub const ORDER_EXPIRATION_BUFFER_SECS: i64 = 14 * 24 * 60 * 60;

/// Minimum enforced withdrawal settlement expiration lead time (14 days; shorter triggers code `1604`).
pub const WITHDRAWAL_MIN_EXPIRATION_SECS: i64 = 14 * 24 * 60 * 60;

/// Recommended withdrawal settlement expiration buffer (15 days = 1,296,000 s).
pub const WITHDRAWAL_EXPIRATION_BUFFER_SECS: i64 = 15 * 24 * 60 * 60;

/// Standard sub-account transfer settlement expiration buffer (21 days = 1,814,400 s).
pub const TRANSFER_EXPIRATION_BUFFER_SECS: i64 = 21 * 24 * 60 * 60;

/// Deterministic monotonic generator of valid Extended settlement [`Nonce`] values in
/// `1..=MAX_SAFE_NONCE` (`1..=2_147_483_647`).
///
/// Extended rejects `nonce == 0` and requires `nonce <= 2^31 - 1` for safe cross-endpoint
/// compatibility; this generator never yields `0` and wraps cleanly from `MAX_SAFE_NONCE` to `1`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct NonceGenerator {
  /// Next raw nonce value that [`next_nonce`](Self::next_nonce) will emit (`1..=MAX_SAFE_NONCE`).
  next_value: u32,
}

impl NonceGenerator {
  /// Creates a generator starting at `1`.
  #[inline]
  pub const fn new() -> Self {
    Self { next_value: 1 }
  }

  /// Creates a generator starting at `initial` (falling back to `1` if `initial` is outside
  /// `1..=MAX_SAFE_NONCE`).
  #[inline]
  pub const fn starting_at(initial: Nonce) -> Self {
    let raw = initial.get();
    let next_value = if raw == 0 || raw > MAX_SAFE_NONCE {
      1
    } else {
      raw
    };
    Self { next_value }
  }

  /// Emits the next valid [`Nonce`] and advances the generator state deterministically.
  #[inline]
  pub fn next_nonce(&mut self) -> Nonce {
    let current = self.next_value;
    self.next_value = if current >= MAX_SAFE_NONCE {
      1
    } else {
      current + 1
    };
    // `next_value` is always maintained in `1..=MAX_SAFE_NONCE`.
    Nonce::new(current)
  }
}

impl Default for NonceGenerator {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Computes the SNIP-12 Starknet order settlement expiration timestamp in Unix **seconds** from
/// an order's `expiry_epoch_millis`.
///
/// Rounds `expiry_epoch_millis` upward to the next whole Unix second (`ceil(ms / 1000)`) and adds
/// [`ORDER_EXPIRATION_BUFFER_SECS`] (14 days). Returns `None` on signed integer overflow or if
/// `expiry_epoch_millis` is negative.
#[inline]
pub const fn order_settlement_expiry_secs(
  expiry_epoch_millis: TimestampMs,
) -> Option<TimestampSec> {
  let ms = expiry_epoch_millis.as_millis();
  if ms < 0 {
    return None;
  }
  let secs_ceil = (ms / 1_000) + if ms % 1_000 != 0 { 1 } else { 0 };
  match secs_ceil.checked_add(ORDER_EXPIRATION_BUFFER_SECS) {
    Some(total) => Some(TimestampSec::new(total)),
    None => None,
  }
}

/// Computes the recommended Starknet withdrawal settlement expiration timestamp in Unix **seconds**
/// (`now_secs + 15 days`).
///
/// Returns `None` on signed integer overflow.
#[inline]
pub const fn withdrawal_settlement_expiry_secs(now_secs: TimestampSec) -> Option<TimestampSec> {
  match now_secs
    .as_secs()
    .checked_add(WITHDRAWAL_EXPIRATION_BUFFER_SECS)
  {
    Some(total) => Some(TimestampSec::new(total)),
    None => None,
  }
}

/// Returns `true` if `expiry_secs` satisfies Extended's mandatory 14-day minimum withdrawal lead
/// time relative to `now_secs` (preventing error `1604`).
#[inline]
pub const fn is_valid_withdrawal_expiry(now_secs: TimestampSec, expiry_secs: TimestampSec) -> bool {
  match expiry_secs.as_secs().checked_sub(now_secs.as_secs()) {
    Some(lead) => lead >= WITHDRAWAL_MIN_EXPIRATION_SECS,
    None => false,
  }
}

/// Computes the standard Starknet sub-account transfer settlement expiration timestamp in Unix
/// **seconds** (`now_secs + 21 days`).
///
/// Returns `None` on signed integer overflow.
#[inline]
pub const fn transfer_settlement_expiry_secs(now_secs: TimestampSec) -> Option<TimestampSec> {
  match now_secs
    .as_secs()
    .checked_add(TRANSFER_EXPIRATION_BUFFER_SECS)
  {
    Some(total) => Some(TimestampSec::new(total)),
    None => None,
  }
}
