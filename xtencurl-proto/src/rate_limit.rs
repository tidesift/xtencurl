//! Deterministic, Sans-I/O rolling-window rate-limit budget tracker for Extended REST and RFQ APIs.

use vitrina::View;

/// Default Extended general REST rate limit (`1,000` requests per minute).
pub const DEFAULT_RATE_LIMIT_PER_MIN: u32 = 1_000;

/// Extended Tier 1 market-maker / high-volume REST rate limit (`4,000` requests per minute).
pub const TIER1_RATE_LIMIT_PER_MIN: u32 = 4_000;

/// Extended Tier 2 REST rate limit (`8,000` requests per minute).
pub const TIER2_RATE_LIMIT_PER_MIN: u32 = 8_000;

/// Extended Tier 3 REST rate limit (`12,000` requests per minute).
pub const TIER3_RATE_LIMIT_PER_MIN: u32 = 12_000;

/// Extended dedicated RFQ order creation rate limit (`60` requests per minute for
/// `POST /api/v1/user/order/rfq`).
pub const RFQ_ORDER_RATE_LIMIT_PER_MIN: u32 = 60;

/// Default rolling rate-limit window duration in milliseconds (`60,000` ms = 1 minute).
pub const DEFAULT_WINDOW_MS: u64 = 60_000;

/// Extended REST rate-limit account tier.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum RateLimitTier {
  /// Default tier (`1,000` requests / minute).
  #[default]
  #[view(str = "standard")]
  Standard,
  /// Tier 1 (`4,000` requests / minute).
  #[view(str = "tier1")]
  Tier1,
  /// Tier 2 (`8,000` requests / minute).
  #[view(str = "tier2")]
  Tier2,
  /// Tier 3 (`12,000` requests / minute).
  #[view(str = "tier3")]
  Tier3,
}

impl RateLimitTier {
  /// Returns the documented per-minute request allowance for this tier.
  #[inline]
  pub const fn requests_per_minute(self) -> u32 {
    match self {
      Self::Standard => DEFAULT_RATE_LIMIT_PER_MIN,
      Self::Tier1 => TIER1_RATE_LIMIT_PER_MIN,
      Self::Tier2 => TIER2_RATE_LIMIT_PER_MIN,
      Self::Tier3 => TIER3_RATE_LIMIT_PER_MIN,
    }
  }
}

/// Identifies which Extended server-side rate-limit bucket governs a request.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum RateLimitBucket {
  /// General REST API bucket (`1,000`–`12,000` req/min depending on [`RateLimitTier`]).
  #[default]
  #[view(str = "general")]
  General,
  /// Dedicated RFQ order placement bucket (`60` req/min on `POST /api/v1/user/order/rfq`).
  #[view(str = "rfqOrder")]
  RfqOrder,
}

/// Configuration for a single [`RateLimitBudget`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  get(const, attrs(inline)),
  with(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RateLimitConfig {
  /// Maximum weight permitted per rolling window.
  max_weight: u32,
  /// Rolling refill window duration in milliseconds.
  window_ms: u64,
}

impl RateLimitConfig {
  /// Creates the Extended general REST rate-limit configuration for `tier`.
  #[inline]
  pub const fn for_tier(tier: RateLimitTier) -> Self {
    Self::new(tier.requests_per_minute(), DEFAULT_WINDOW_MS)
  }

  /// Creates the default Extended general REST configuration (`1,000` req / `60,000` ms).
  #[inline]
  pub const fn standard_default() -> Self {
    Self::for_tier(RateLimitTier::Standard)
  }

  /// Creates the Extended RFQ order creation configuration (`60` req / `60,000` ms).
  #[inline]
  pub const fn rfq_order_default() -> Self {
    Self::new(RFQ_ORDER_RATE_LIMIT_PER_MIN, DEFAULT_WINDOW_MS)
  }
}

impl Default for RateLimitConfig {
  #[inline]
  fn default() -> Self {
    Self::standard_default()
  }
}

/// Deterministic, Sans-I/O weight-based rolling-window rate-limit budget tracker.
///
/// Tracks consumption across a rolling refill window and explicit server `Retry-After` cool-downs
/// using caller-supplied monotonic millisecond timestamps (`now_ms`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, View)]
#[view(get(const, attrs(inline)))]
pub struct RateLimitBudget {
  /// Normalized rate-limit configuration.
  config: RateLimitConfig,
  /// Remaining weight scaled by `window_ms` for exact integer refill arithmetic without drift.
  #[view(skip)]
  scaled_available: u128,
  #[view(skip)]
  last_refill_ms: u64,
  #[view(skip)]
  blocked_until_ms: u64,
}

impl RateLimitBudget {
  /// Creates a new full budget initialized at `now_ms`.
  #[inline]
  pub const fn new(config: RateLimitConfig, now_ms: u64) -> Self {
    let window_ms = if config.window_ms == 0 {
      1
    } else {
      config.window_ms
    };
    let normalized = RateLimitConfig {
      max_weight: config.max_weight,
      window_ms,
    };
    Self {
      config: normalized,
      scaled_available: (normalized.max_weight as u128) * (window_ms as u128),
      last_refill_ms: now_ms,
      blocked_until_ms: now_ms,
    }
  }

  /// Creates a general REST budget for `tier` initialized at `now_ms`.
  #[inline]
  pub const fn for_tier(tier: RateLimitTier, now_ms: u64) -> Self {
    Self::new(RateLimitConfig::for_tier(tier), now_ms)
  }

  /// Creates the dedicated RFQ order creation budget (`60` req/min) initialized at `now_ms`.
  #[inline]
  pub const fn rfq_order_default(now_ms: u64) -> Self {
    Self::new(RateLimitConfig::rfq_order_default(), now_ms)
  }

  fn refill(&mut self, now_ms: u64) {
    let elapsed = now_ms.saturating_sub(self.last_refill_ms);
    if elapsed == 0 {
      return;
    }
    self.last_refill_ms = now_ms;
    let capacity = (self.config.max_weight as u128) * (self.config.window_ms as u128);
    let added = (elapsed as u128).saturating_mul(self.config.max_weight as u128);
    self.scaled_available = self.scaled_available.saturating_add(added).min(capacity);
  }

  /// Returns the whole-unit weight currently available at `now_ms` (`0` while a server cooldown is active).
  #[inline]
  pub fn available(&mut self, now_ms: u64) -> u32 {
    self.refill(now_ms);
    if now_ms < self.blocked_until_ms {
      return 0;
    }
    (self.scaled_available / (self.config.window_ms as u128)) as u32
  }

  /// Attempts to reserve `weight` units at `now_ms`.
  ///
  /// Returns `Ok(())` if the budget covers `weight`, or `Err(wait_ms)` indicating how many
  /// milliseconds to wait before retrying.
  pub fn try_acquire(&mut self, weight: u32, now_ms: u64) -> Result<(), u64> {
    self.refill(now_ms);
    if now_ms < self.blocked_until_ms {
      return Err(self.blocked_until_ms - now_ms);
    }
    if weight == 0 {
      return Ok(());
    }
    let max_weight = self.config.max_weight;
    if max_weight == 0 {
      return Err(self.config.window_ms);
    }

    let needed = (weight as u128) * (self.config.window_ms as u128);
    if self.scaled_available >= needed {
      self.scaled_available -= needed;
      return Ok(());
    }

    let deficit = needed - self.scaled_available;
    let wait_ms = deficit.div_ceil(max_weight as u128);
    Err(u64::try_from(wait_ms).unwrap_or(u64::MAX))
  }

  /// Records a server-requested cooldown (`HTTP 429`, error `1155`, or `1950`) lasting
  /// `cooldown_ms` from `now_ms`.
  #[inline]
  pub fn record_rate_limited(&mut self, now_ms: u64, cooldown_ms: u64) {
    self.refill(now_ms);
    self.scaled_available = 0;
    let until = now_ms.saturating_add(cooldown_ms);
    if until > self.blocked_until_ms {
      self.blocked_until_ms = until;
    }
  }

  /// Returns the remaining server cooldown in milliseconds at `now_ms`, or `0` if unblocked.
  #[inline]
  pub const fn cooldown_remaining_ms(&self, now_ms: u64) -> u64 {
    self.blocked_until_ms.saturating_sub(now_ms)
  }
}

/// Combined Extended rate-limit tracker managing both the general REST bucket and the separate
/// `60 req/min` RFQ order creation bucket.
#[derive(Debug, Copy, Clone, PartialEq, Eq, View)]
#[view(get(const, attrs(inline)))]
pub struct ExtendedRateLimiter {
  /// General REST API rate-limit bucket.
  general: RateLimitBudget,
  /// Dedicated RFQ order creation bucket (`POST /api/v1/user/order/rfq`).
  rfq_order: RateLimitBudget,
}

impl ExtendedRateLimiter {
  /// Creates a combined rate limiter for `tier` initialized at `now_ms`.
  #[inline]
  pub const fn for_tier(tier: RateLimitTier, now_ms: u64) -> Self {
    Self {
      general: RateLimitBudget::for_tier(tier, now_ms),
      rfq_order: RateLimitBudget::rfq_order_default(now_ms),
    }
  }

  /// Creates a combined rate limiter from explicit general and RFQ bucket configurations.
  #[inline]
  pub const fn new(general: RateLimitConfig, rfq_order: RateLimitConfig, now_ms: u64) -> Self {
    Self {
      general: RateLimitBudget::new(general, now_ms),
      rfq_order: RateLimitBudget::new(rfq_order, now_ms),
    }
  }

  /// Attempts to acquire `weight` from the appropriate bucket(s) at `now_ms`.
  ///
  /// RFQ order requests consume from both the dedicated `60 req/min` RFQ bucket and the general
  /// REST bucket atomically: if either bucket cannot accommodate `weight`, neither bucket is
  /// debited and the maximum required wait time in milliseconds is returned.
  pub fn try_acquire(
    &mut self,
    bucket: RateLimitBucket,
    weight: u32,
    now_ms: u64,
  ) -> Result<(), u64> {
    match bucket {
      RateLimitBucket::General => self.general.try_acquire(weight, now_ms),
      RateLimitBucket::RfqOrder => {
        let mut general_probe = self.general;
        let mut rfq_probe = self.rfq_order;
        let general_res = general_probe.try_acquire(weight, now_ms);
        let rfq_res = rfq_probe.try_acquire(weight, now_ms);
        match (general_res, rfq_res) {
          (Ok(()), Ok(())) => {
            self.general = general_probe;
            self.rfq_order = rfq_probe;
            Ok(())
          }
          (Err(w1), Err(w2)) => Err(w1.max(w2)),
          (Err(w), Ok(())) | (Ok(()), Err(w)) => Err(w),
        }
      }
    }
  }

  /// Records a rate-limit cooldown against `bucket`.
  #[inline]
  pub fn record_rate_limited(&mut self, bucket: RateLimitBucket, now_ms: u64, cooldown_ms: u64) {
    match bucket {
      RateLimitBucket::General => self.general.record_rate_limited(now_ms, cooldown_ms),
      RateLimitBucket::RfqOrder => self.rfq_order.record_rate_limited(now_ms, cooldown_ms),
    }
  }
}
