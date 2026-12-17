//! Deterministic, `no_std + alloc` L2 order book state applier for Extended snapshots and deltas.
//!
//! Extended order book streams deliver both full snapshots (`SNAPSHOT`) and incremental deltas
//! (`DELTA`):
//! - Full-book deltas supply `q` (quantity delta) and optional `c` (cumulative absolute quantity
//!   at the price level). When `c` is present, it sets the level directly (deleting when `<= 0`);
//!   when `c` is omitted, `q` is added to the current resting level (deleting when the sum `<= 0`).
//! - Top-of-book (`depth=1`, `"d": "1"`) updates omit `c` and replace the entire BBO state.

use std::{collections::BTreeMap, vec::Vec};

use thiserror::Error;
use vitrina::View;
use xtencurl_types::{
  Decimal, MarketName, TimestampMs, Utf8Bytes, WsOrderBookEventType, WsV1EventType, WsV2EventType,
  rest::info::OrderBookSnapshot,
  ws::{
    v1::{WsOrderBookData, WsOrderBookLevel, WsV1Envelope},
    v2::WsV2PushEnvelope,
  },
};

/// Detail payload for [`L2BookError::MarketMismatch`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct BookMarketMismatch {
  /// Market symbol owned by the [`L2BookState`].
  expected: MarketName,
  /// Market symbol received on the incoming snapshot or delta.
  actual: MarketName,
}

/// Error returned when applying an order book snapshot or delta to [`L2BookState`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum L2BookError {
  /// A `DELTA` message arrived before any initial `SNAPSHOT` initialized the book.
  #[error("received order book delta before initial snapshot")]
  DeltaBeforeSnapshot,
  /// Incoming update targeted a different market than this [`L2BookState`].
  #[error("order book market mismatch: expected {}, got {}", .0.expected(), .0.actual())]
  MarketMismatch(BookMarketMismatch),
  /// Applying a quantity delta overflowed 96-bit decimal arithmetic.
  #[error("decimal arithmetic overflow while applying order book delta")]
  ArithmeticOverflow,
  /// An unrecognized order book event type string could not be classified as snapshot or delta.
  #[error("unknown order book event type: {0}")]
  UnknownEventType(Utf8Bytes),
  /// A WS v2 push envelope contained no `data` payload or a non-orderbook event type.
  #[error("order book envelope missing snapshot/delta data")]
  MissingData,
}

/// Deterministic local L2 order book reconstructed from Extended REST snapshots and WebSocket v1/v2
/// `SNAPSHOT` / `DELTA` frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L2BookState {
  market: MarketName,
  bids: BTreeMap<Decimal, Decimal>,
  asks: BTreeMap<Decimal, Decimal>,
  has_snapshot: bool,
  is_bbo: bool,
  last_seq: Option<u64>,
  last_ts: Option<TimestampMs>,
}

impl L2BookState {
  /// Creates an empty, uninitialized order book for `market`.
  #[inline]
  pub fn new(market: impl Into<MarketName>) -> Self {
    Self {
      market: market.into(),
      bids: BTreeMap::new(),
      asks: BTreeMap::new(),
      has_snapshot: false,
      is_bbo: false,
      last_seq: None,
      last_ts: None,
    }
  }

  /// Returns the market symbol tracked by this book.
  #[inline]
  pub const fn market(&self) -> &MarketName {
    &self.market
  }

  /// Returns `true` once at least one snapshot has initialized the book.
  #[inline]
  pub const fn has_snapshot(&self) -> bool {
    self.has_snapshot
  }

  /// Returns `true` if the most recent WebSocket update came from a `depth=1` BBO stream.
  #[inline]
  pub const fn is_bbo(&self) -> bool {
    self.is_bbo
  }

  /// Returns the sequence number of the last applied WebSocket update, if any.
  #[inline]
  pub const fn last_seq(&self) -> Option<u64> {
    self.last_seq
  }

  /// Returns the server timestamp of the last applied WebSocket update, if any.
  #[inline]
  pub const fn last_ts(&self) -> Option<TimestampMs> {
    self.last_ts
  }

  /// Returns the number of resting bid price levels.
  #[inline]
  pub fn bid_len(&self) -> usize {
    self.bids.len()
  }

  /// Returns the number of resting ask price levels.
  #[inline]
  pub fn ask_len(&self) -> usize {
    self.asks.len()
  }

  /// Clears all levels and resets snapshot/sequence state (call on reconnect or sequence gap).
  #[inline]
  pub fn reset(&mut self) {
    self.bids.clear();
    self.asks.clear();
    self.has_snapshot = false;
    self.is_bbo = false;
    self.last_seq = None;
    self.last_ts = None;
  }

  /// Replaces the local book with a REST `GET /api/v1/info/markets/{market}/orderbook` snapshot.
  pub fn apply_rest_snapshot(&mut self, snapshot: &OrderBookSnapshot) -> Result<(), L2BookError> {
    self.check_market(snapshot.market())?;
    self.bids.clear();
    self.asks.clear();
    for level in snapshot.bid() {
      if level.qty().is_positive() {
        self.bids.insert(level.price(), level.qty());
      }
    }
    for level in snapshot.ask() {
      if level.qty().is_positive() {
        self.asks.insert(level.price(), level.qty());
      }
    }
    self.has_snapshot = true;
    self.is_bbo = false;
    self.last_seq = None;
    self.last_ts = None;
    Ok(())
  }

  /// Applies a WebSocket v1 order book envelope (`WsV1Envelope<WsOrderBookData>`).
  ///
  /// Resolves snapshot vs. delta from `envelope.event_type()` first, falling back to
  /// `data.event_type()` and treating `depth == Some("1")` as a snapshot when untagged.
  pub fn apply_ws_v1_envelope(
    &mut self,
    envelope: &WsV1Envelope<WsOrderBookData>,
  ) -> Result<(), L2BookError> {
    let data = envelope.data();
    let kind = match envelope.event_type() {
      Some(WsV1EventType::Snapshot) => WsOrderBookEventType::Snapshot,
      Some(WsV1EventType::Delta) => WsOrderBookEventType::Delta,
      Some(other) => {
        return Err(L2BookError::UnknownEventType(Utf8Bytes::copy_from_str(
          other.as_str(),
        )));
      }
      None => match data.event_type() {
        Some(k) => k.clone(),
        None if data.depth() == Some("1") => WsOrderBookEventType::Snapshot,
        None => return Err(L2BookError::MissingData),
      },
    };
    self.apply_ws_orderbook(&kind, data, envelope.ts(), envelope.seq())
  }

  /// Applies a WebSocket v2 order book push envelope (`ORDERBOOKS.SNAPSHOT` / `ORDERBOOKS.DELTA`).
  pub fn apply_ws_v2_push(
    &mut self,
    envelope: &WsV2PushEnvelope<WsOrderBookData>,
  ) -> Result<(), L2BookError> {
    let Some(data) = envelope.data() else {
      return Err(L2BookError::MissingData);
    };
    let kind = match envelope.event_type() {
      WsV2EventType::OrderbooksSnapshot => WsOrderBookEventType::Snapshot,
      WsV2EventType::OrderbooksDelta => WsOrderBookEventType::Delta,
      other => {
        return Err(L2BookError::UnknownEventType(Utf8Bytes::copy_from_str(
          other.as_str(),
        )));
      }
    };
    self.apply_ws_orderbook(&kind, data, envelope.ts(), envelope.seq())
  }

  /// Applies a WebSocket order book payload given an explicit [`WsOrderBookEventType`].
  ///
  /// On delta updates, any arithmetic error leaves the existing book unmodified.
  pub fn apply_ws_orderbook(
    &mut self,
    kind: &WsOrderBookEventType,
    data: &WsOrderBookData,
    ts: TimestampMs,
    seq: u64,
  ) -> Result<(), L2BookError> {
    self.check_market(data.market())?;
    match kind {
      WsOrderBookEventType::Snapshot => {
        self.bids.clear();
        self.asks.clear();
        for level in data.bids() {
          let qty = level.cumulative_qty().unwrap_or(level.qty());
          if qty.is_positive() {
            self.bids.insert(level.price(), qty);
          }
        }
        for level in data.asks() {
          let qty = level.cumulative_qty().unwrap_or(level.qty());
          if qty.is_positive() {
            self.asks.insert(level.price(), qty);
          }
        }
        self.has_snapshot = true;
        self.is_bbo = data.depth() == Some("1");
        self.last_seq = Some(seq);
        self.last_ts = Some(ts);
        Ok(())
      }
      WsOrderBookEventType::Delta => {
        if !self.has_snapshot {
          return Err(L2BookError::DeltaBeforeSnapshot);
        }
        // Compute updated maps atomically so a mid-frame overflow cannot leave a torn book.
        let mut next_bids = self.bids.clone();
        let mut next_asks = self.asks.clone();
        apply_delta_side(&mut next_bids, data.bids())?;
        apply_delta_side(&mut next_asks, data.asks())?;
        self.bids = next_bids;
        self.asks = next_asks;
        self.is_bbo = data.depth() == Some("1");
        self.last_seq = Some(seq);
        self.last_ts = Some(ts);
        Ok(())
      }
      other => Err(L2BookError::UnknownEventType(Utf8Bytes::copy_from_str(
        other.as_str(),
      ))),
    }
  }

  fn check_market(&self, actual: &MarketName) -> Result<(), L2BookError> {
    if actual != &self.market {
      return Err(L2BookError::MarketMismatch(BookMarketMismatch::new(
        self.market.clone(),
        actual.clone(),
      )));
    }
    Ok(())
  }

  /// Returns the highest resting bid `(price, qty)`, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<(Decimal, Decimal)> {
    self.bids.last_key_value().map(|(&p, &q)| (p, q))
  }

  /// Returns the lowest resting ask `(price, qty)`, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<(Decimal, Decimal)> {
    self.asks.first_key_value().map(|(&p, &q)| (p, q))
  }

  /// Returns the exact mid-price `(best_bid + best_ask) / 2`, or `None` if either side is empty
  /// or arithmetic overflows.
  #[inline]
  pub fn mid_price(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    bid.checked_add(ask)?.checked_div(Decimal::from(2u8))
  }

  /// Returns the top-of-book spread `best_ask - best_bid`, or `None` if either side is empty or
  /// arithmetic overflows.
  #[inline]
  pub fn spread(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    ask.checked_sub(bid)
  }

  /// Returns up to `depth` top bids ordered from highest price to lowest price.
  pub fn top_bids(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    let mut out = Vec::with_capacity(depth.min(self.bids.len()));
    for (&price, &qty) in self.bids.iter().rev().take(depth) {
      out.push((price, qty));
    }
    out
  }

  /// Returns up to `depth` top asks ordered from lowest price to highest price.
  pub fn top_asks(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    let mut out = Vec::with_capacity(depth.min(self.asks.len()));
    for (&price, &qty) in self.asks.iter().take(depth) {
      out.push((price, qty));
    }
    out
  }

  /// Iterates over all resting bid levels ordered from highest price to lowest price.
  #[inline]
  pub fn bids_desc(&self) -> impl Iterator<Item = (Decimal, Decimal)> + '_ {
    self.bids.iter().rev().map(|(&p, &q)| (p, q))
  }

  /// Iterates over all resting ask levels ordered from lowest price to highest price.
  #[inline]
  pub fn asks_asc(&self) -> impl Iterator<Item = (Decimal, Decimal)> + '_ {
    self.asks.iter().map(|(&p, &q)| (p, q))
  }
}

fn apply_delta_side(
  book: &mut BTreeMap<Decimal, Decimal>,
  levels: &[WsOrderBookLevel],
) -> Result<(), L2BookError> {
  for level in levels {
    let price = level.price();
    let next_qty = match level.cumulative_qty() {
      Some(abs) => abs,
      None => {
        let existing = book.get(&price).copied().unwrap_or(Decimal::ZERO);
        existing
          .checked_add(level.qty())
          .ok_or(L2BookError::ArithmeticOverflow)?
      }
    };
    if next_qty.is_positive() {
      book.insert(price, next_qty);
    } else {
      book.remove(&price);
    }
  }
  Ok(())
}
