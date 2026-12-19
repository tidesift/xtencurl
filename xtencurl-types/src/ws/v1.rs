//! WebSocket v1 URL-routed stream descriptors, envelopes, and event payloads
//! (`/stream.extended.exchange/v1/...`).

use core::fmt::Write as _;
use std::{boxed::Box, string::String};

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{CandleInterval, CandleType, WsOrderBookEventType, WsV1EventType},
  ids::{MarketName, TimestampMs},
  rest::{
    account::{Balance, Position, SpotBalance},
    order::{AccountTrade, Order},
    transfer::{DepositStatusUpdate, WithdrawalStatusUpdate},
  },
};

/// Parameters for a WebSocket v1 order book stream (`/orderbooks[/rfq][/{market}][?depth=1]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsV1OrderbooksStream {
  /// Optional market symbol filter (`None` subscribes to all markets).
  #[view(option, default(value = None))]
  market: Option<MarketName>,
  /// Optional book depth limit (for example, `Some(1)` for 10 ms BBO snapshots).
  #[view(option, default(value = None))]
  depth: Option<u32>,
  /// When `true`, connects to `/orderbooks/rfq` for the real resting RFQ book.
  #[view(default(value = false))]
  rfq: bool,
}

/// Parameters for a WebSocket v1 candlestick stream (`/candles/{market}/{candleType}?interval=...`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsV1CandlesStream {
  /// Target market symbol.
  market: MarketName,
  /// Candle price series (`trades`, `mark-prices`, or `index-prices`).
  candle_type: CandleType,
  /// ISO-8601 candle interval (for example, `PT1M`).
  interval: CandleInterval,
}

/// URL-routed WebSocket v1 stream selector (`/stream.extended.exchange/v1/...`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsV1Stream {
  /// L2 / BBO order book stream (`/orderbooks` or `/orderbooks/rfq`).
  Orderbooks(WsV1OrderbooksStream),
  /// Public executed trades stream (`/publicTrades[/{market}]`).
  PublicTrades(Option<MarketName>),
  /// Perpetual funding rate pushes (`/funding[/{market}]`).
  Funding(Option<MarketName>),
  /// Real-time candlestick pushes (`/candles/{market}/{candleType}?interval=...`).
  Candles(WsV1CandlesStream),
  /// Mark price stream (`/prices/mark[/{market}]`).
  MarkPrices(Option<MarketName>),
  /// Index price stream (`/prices/index[/{market}]`).
  IndexPrices(Option<MarketName>),
  /// Private authenticated account stream (`/account`; requires `X-Api-Key` header).
  Account,
}

impl WsV1Stream {
  /// Returns `true` if the HTTP Upgrade handshake requires an `X-Api-Key` header.
  #[inline]
  pub const fn requires_auth(&self) -> bool {
    matches!(self, Self::Account)
  }

  /// Renders the canonical path and query string relative to the WebSocket host
  /// (starting with `/stream.extended.exchange/v1/...`).
  pub fn path_and_query(&self) -> String {
    let mut path = String::from("/stream.extended.exchange/v1/");
    match self {
      Self::Orderbooks(cfg) => {
        path.push_str("orderbooks");
        if cfg.rfq() {
          path.push_str("/rfq");
        }
        if let Some(market) = cfg.market() {
          path.push('/');
          path.push_str(market.as_str());
        }
        if let Some(depth) = cfg.depth() {
          let _ = write!(path, "?depth={depth}");
        }
      }
      Self::PublicTrades(market) => {
        path.push_str("publicTrades");
        if let Some(market) = market {
          path.push('/');
          path.push_str(market.as_str());
        }
      }
      Self::Funding(market) => {
        path.push_str("funding");
        if let Some(market) = market {
          path.push('/');
          path.push_str(market.as_str());
        }
      }
      Self::Candles(cfg) => {
        let _ = write!(
          path,
          "candles/{}/{}?interval={}",
          cfg.market().as_str(),
          cfg.candle_type().as_str(),
          cfg.interval().as_str()
        );
      }
      Self::MarkPrices(market) => {
        path.push_str("prices/mark");
        if let Some(market) = market {
          path.push('/');
          path.push_str(market.as_str());
        }
      }
      Self::IndexPrices(market) => {
        path.push_str("prices/index");
        if let Some(market) = market {
          path.push('/');
          path.push_str(market.as_str());
        }
      }
      Self::Account => {
        path.push_str("account");
      }
    }
    path
  }
}

/// Generic WebSocket v1 message envelope (`{type?, data, ts, seq, sourceEventId?, error?}`).
///
/// Note that `event_type` (`"type"`) is omitted on `publicTrades`, `funding`, and `candles`
/// streams, and `seq` is monotonic starting at `1`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV1Envelope<T> {
  /// Optional top-level event type tag (omitted on `publicTrades`, `funding`, `candles`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "type", default, skip_serializing_if = "Option::is_none")
  )]
  event_type: Option<WsV1EventType>,
  /// Stream payload.
  #[view(get(by = ref))]
  data: T,
  /// Server publish timestamp in Unix milliseconds.
  ts: TimestampMs,
  /// Monotonic per-connection sequence number starting at `1`.
  seq: u64,
  /// Optional upstream matching/oracle event identifier (`prices/mark`, `prices/index`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  source_event_id: Option<i64>,
  /// Optional server error message.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<Utf8Bytes>,
}

impl<T> WsV1Envelope<T> {
  /// Consumes the envelope and returns its inner payload.
  #[inline]
  pub fn into_data(self) -> T {
    self.data
  }
}

/// Single price level inside [`WsOrderBookData`].
///
/// Full-book deltas carry `q` (quantity delta) and optional `c` (cumulative absolute quantity at
/// the level). BBO (`depth=1`) snapshots omit `c`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsOrderBookLevel {
  /// Quantity or quantity delta at this price level (wire key `"q"`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  qty: Decimal,
  /// Price of this level (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Optional absolute quantity after applying delta (wire key `"c"`; omitted on `depth=1`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "c", default, skip_serializing_if = "Option::is_none")
  )]
  cumulative_qty: Option<Decimal>,
}

/// Order book snapshot or delta payload (`{t?, m, b, a, d?}`) delivered on WS v1 `/orderbooks`
/// and WS v2 `ORDERBOOKS.SNAPSHOT` / `ORDERBOOKS.DELTA`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsOrderBookData {
  /// Update kind (`"SNAPSHOT"` or `"DELTA"`, wire key `"t"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "t", default, skip_serializing_if = "Option::is_none")
  )]
  event_type: Option<WsOrderBookEventType>,
  /// Market symbol (wire key `"m"`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  market: MarketName,
  /// Bid levels (wire key `"b"`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "b"))]
  bids: ThinVec<WsOrderBookLevel>,
  /// Ask levels (wire key `"a"`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  asks: ThinVec<WsOrderBookLevel>,
  /// Optional depth tag emitted by `depth=1` streams (wire key `"d"`, e.g. `"1"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "d", default, skip_serializing_if = "Option::is_none")
  )]
  depth: Option<Utf8Bytes>,
}

/// Mark or index price payload (`{m, p, ts}`) delivered on WS v1 `/prices/{mark,index}` and
/// WS v2 `PRICES.MARK` / `PRICES.INDEX`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsPriceData {
  /// Market symbol (wire key `"m"`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  market: MarketName,
  /// Mark or index price (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Price timestamp in Unix milliseconds (wire key `"ts"`).
  ts: TimestampMs,
}

/// Wrapper object `{"orders": [...]}` delivered on `ORDER` / `ACCOUNT.ORDER` WebSocket pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountOrdersData {
  /// Updated order records.
  #[view(get(const = false))]
  orders: ThinVec<Order>,
}

/// Wrapper object `{"trades": [...]}` delivered on `TRADE` / `ACCOUNT.TRADE` WebSocket pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountTradesData {
  /// Executed account fill records.
  #[view(get(const = false))]
  trades: ThinVec<AccountTrade>,
}

/// Wrapper object `{"balance": {...}}` delivered on `BALANCE` / `ACCOUNT.BALANCE` WebSocket pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountBalanceData {
  /// Updated collateral balance snapshot.
  balance: Balance,
}

/// Wrapper object `{"positions": [...]}` delivered on `POSITION` / `ACCOUNT.POSITION` pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountPositionsData {
  /// Updated perpetual position snapshots.
  #[view(get(const = false))]
  positions: ThinVec<Position>,
}

/// Wrapper object `{"spotBalances": [...]}` delivered on `SPOT_BALANCE` / `ACCOUNT.SPOT_BALANCE`
/// WebSocket pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountSpotBalancesData {
  /// Updated spot asset holdings (`updatedAt` in Unix seconds).
  #[view(get(const = false))]
  spot_balances: ThinVec<SpotBalance>,
}

/// Typed private account event payload delivered on WebSocket v1 `/account`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsAccountEvent {
  /// Order lifecycle update batch (`"ORDER"`).
  Order(WsAccountOrdersData),
  /// Account fill batch (`"TRADE"`).
  Trade(WsAccountTradesData),
  /// Collateral balance update (`"BALANCE"`).
  Balance(Box<WsAccountBalanceData>),
  /// Perpetual position update batch (`"POSITION"`).
  Position(WsAccountPositionsData),
  /// Spot asset holdings update batch (`"SPOT_BALANCE"`).
  SpotBalance(WsAccountSpotBalancesData),
  /// Deposit status update (`"DEPOSIT"`).
  Deposit(Box<DepositStatusUpdate>),
  /// Withdrawal status update (`"WITHDRAWAL"`).
  Withdrawal(Box<WithdrawalStatusUpdate>),
}

impl WsAccountEvent {
  /// Returns the WebSocket v1 wire `"type"` tag for this event.
  #[inline]
  pub const fn wire_type(&self) -> &'static str {
    match self {
      Self::Order(_) => "ORDER",
      Self::Trade(_) => "TRADE",
      Self::Balance(_) => "BALANCE",
      Self::Position(_) => "POSITION",
      Self::SpotBalance(_) => "SPOT_BALANCE",
      Self::Deposit(_) => "DEPOSIT",
      Self::Withdrawal(_) => "WITHDRAWAL",
    }
  }
}

/// Complete WebSocket v1 `/account` frame pairing a typed [`WsAccountEvent`] with envelope metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct WsV1AccountMessage {
  /// Discriminated account event payload.
  event: WsAccountEvent,
  /// Server publish timestamp in Unix milliseconds.
  ts: TimestampMs,
  /// Monotonic per-connection sequence number starting at `1`.
  seq: u64,
  /// Optional upstream event identifier.
  source_event_id: Option<i64>,
  /// Optional initial snapshot indicator.
  is_snapshot: Option<bool>,
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::utils::serde::BufferedValue;

  const ACCOUNT_EVENT_VARIANTS: &[&str] = &[
    "ORDER",
    "TRADE",
    "BALANCE",
    "POSITION",
    "SPOT_BALANCE",
    "DEPOSIT",
    "WITHDRAWAL",
  ];

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WrappedV1Deposit {
    deposit: DepositStatusUpdate,
  }

  #[derive(Deserialize)]
  #[serde(untagged)]
  enum WireV1Deposit {
    Wrapped(WrappedV1Deposit),
    Flat(DepositStatusUpdate),
  }

  impl WireV1Deposit {
    fn into_inner(self) -> DepositStatusUpdate {
      match self {
        Self::Wrapped(w) => w.deposit,
        Self::Flat(d) => d,
      }
    }
  }

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WrappedV1Withdrawal {
    withdrawal: WithdrawalStatusUpdate,
  }

  #[derive(Deserialize)]
  #[serde(untagged)]
  enum WireV1Withdrawal {
    Wrapped(WrappedV1Withdrawal),
    Flat(WithdrawalStatusUpdate),
  }

  impl WireV1Withdrawal {
    fn into_inner(self) -> WithdrawalStatusUpdate {
      match self {
        Self::Wrapped(w) => w.withdrawal,
        Self::Flat(w) => w,
      }
    }
  }

  fn decode_buffered_event<E: DeError>(tag: &str, raw: BufferedValue) -> Result<WsAccountEvent, E> {
    match tag {
      "ORDER" => Ok(WsAccountEvent::Order(raw.deserialize_into()?)),
      "TRADE" => Ok(WsAccountEvent::Trade(raw.deserialize_into()?)),
      "BALANCE" => Ok(WsAccountEvent::Balance(Box::new(raw.deserialize_into()?))),
      "POSITION" => Ok(WsAccountEvent::Position(raw.deserialize_into()?)),
      "SPOT_BALANCE" => Ok(WsAccountEvent::SpotBalance(raw.deserialize_into()?)),
      "DEPOSIT" => Ok(WsAccountEvent::Deposit(Box::new(
        raw.deserialize_into::<WireV1Deposit, E>()?.into_inner(),
      ))),
      "WITHDRAWAL" => Ok(WsAccountEvent::Withdrawal(Box::new(
        raw.deserialize_into::<WireV1Withdrawal, E>()?.into_inner(),
      ))),
      other => Err(E::unknown_variant(other, ACCOUNT_EVENT_VARIANTS)),
    }
  }

  impl Serialize for WsV1AccountMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut len = 4;
      if self.source_event_id.is_some() {
        len += 1;
      }
      if self.is_snapshot.is_some() {
        len += 1;
      }
      let mut map = serializer.serialize_map(Some(len))?;
      map.serialize_entry("type", self.event.wire_type())?;
      match &self.event {
        WsAccountEvent::Order(v) => map.serialize_entry("data", v)?,
        WsAccountEvent::Trade(v) => map.serialize_entry("data", v)?,
        WsAccountEvent::Balance(v) => map.serialize_entry("data", v)?,
        WsAccountEvent::Position(v) => map.serialize_entry("data", v)?,
        WsAccountEvent::SpotBalance(v) => map.serialize_entry("data", v)?,
        WsAccountEvent::Deposit(v) => map.serialize_entry("data", v)?,
        WsAccountEvent::Withdrawal(v) => map.serialize_entry("data", v)?,
      }
      map.serialize_entry("ts", &self.ts)?;
      map.serialize_entry("seq", &self.seq)?;
      if let Some(source_event_id) = self.source_event_id {
        map.serialize_entry("sourceEventId", &source_event_id)?;
      }
      if let Some(is_snapshot) = self.is_snapshot {
        map.serialize_entry("isSnapshot", &is_snapshot)?;
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsV1AccountMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct AccountMessageVisitor;

      impl<'de> Visitor<'de> for AccountMessageVisitor {
        type Value = WsV1AccountMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WebSocket v1 account event object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<Utf8Bytes> = None;
          let mut event: Option<WsAccountEvent> = None;
          let mut raw_data: Option<BufferedValue> = None;
          let mut ts: Option<TimestampMs> = None;
          let mut seq: Option<u64> = None;
          let mut source_event_id: Option<Option<i64>> = None;
          let mut is_snapshot: Option<Option<bool>> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if kind.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                kind = Some(map.next_value()?);
              }
              "data" => {
                if event.is_some() || raw_data.is_some() {
                  return Err(A::Error::duplicate_field("data"));
                }
                if let Some(ref tag) = kind {
                  let parsed = match tag.as_str() {
                    "ORDER" => WsAccountEvent::Order(map.next_value()?),
                    "TRADE" => WsAccountEvent::Trade(map.next_value()?),
                    "BALANCE" => WsAccountEvent::Balance(Box::new(map.next_value()?)),
                    "POSITION" => WsAccountEvent::Position(map.next_value()?),
                    "SPOT_BALANCE" => WsAccountEvent::SpotBalance(map.next_value()?),
                    "DEPOSIT" => WsAccountEvent::Deposit(Box::new(
                      map.next_value::<WireV1Deposit>()?.into_inner(),
                    )),
                    "WITHDRAWAL" => WsAccountEvent::Withdrawal(Box::new(
                      map.next_value::<WireV1Withdrawal>()?.into_inner(),
                    )),
                    other => {
                      return Err(A::Error::unknown_variant(other, ACCOUNT_EVENT_VARIANTS));
                    }
                  };
                  event = Some(parsed);
                } else {
                  raw_data = Some(map.next_value()?);
                }
              }
              "ts" => {
                if ts.is_some() {
                  return Err(A::Error::duplicate_field("ts"));
                }
                ts = Some(map.next_value()?);
              }
              "seq" => {
                if seq.is_some() {
                  return Err(A::Error::duplicate_field("seq"));
                }
                seq = Some(map.next_value()?);
              }
              "sourceEventId" => {
                if source_event_id.is_some() {
                  return Err(A::Error::duplicate_field("sourceEventId"));
                }
                source_event_id = Some(map.next_value()?);
              }
              "isSnapshot" => {
                if is_snapshot.is_some() {
                  return Err(A::Error::duplicate_field("isSnapshot"));
                }
                is_snapshot = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["type", "data", "ts", "seq", "sourceEventId", "isSnapshot"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let kind = kind.ok_or_else(|| A::Error::missing_field("type"))?;
          let event = match (event, raw_data) {
            (Some(ev), None) => ev,
            (None, Some(raw)) => decode_buffered_event(kind.as_str(), raw)?,
            (None, None) => return Err(A::Error::missing_field("data")),
            (Some(_), Some(_)) => unreachable!(),
          };
          let ts = ts.ok_or_else(|| A::Error::missing_field("ts"))?;
          let seq = seq.ok_or_else(|| A::Error::missing_field("seq"))?;

          Ok(WsV1AccountMessage {
            event,
            ts,
            seq,
            source_event_id: source_event_id.flatten(),
            is_snapshot: is_snapshot.flatten(),
          })
        }
      }

      deserializer.deserialize_map(AccountMessageVisitor)
    }
  }
};
