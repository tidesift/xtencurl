//! WebSocket v2 multiplexed JSON-RPC 2.0 stream models (`/stream.extended.exchange/v2/rpc`).

use core::{fmt, str::FromStr};
use std::{boxed::Box, format, string::String};

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::{
    ApiStatus, CandleInterval, WsV2BookDepth, WsV2CandleType, WsV2EventType, WsV2Method,
    WsV2PriceType,
  },
  error::ErrorCode,
  ids::{AccountId, MarketName, TimestampMs},
  rest::transfer::{DepositStatusUpdate, WithdrawalStatusUpdate},
  ws::v1::{
    WsAccountBalanceData, WsAccountOrdersData, WsAccountPositionsData, WsAccountSpotBalancesData,
    WsAccountTradesData,
  },
};

/// JSON-RPC 2.0 request / response correlation identifier on WS v2 `/v2/rpc`.
///
/// **Live-verified wire quirk:** clients send numeric `"id": 1`, while Extended's server responds
/// with string `"id": "1"`. This type serializes canonically as `u64` and deserializes both JSON
/// unsigned integers (`1`) and decimal numeric strings (`"1"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct WsV2RpcId(u64);

impl WsV2RpcId {
  /// Creates a [`WsV2RpcId`] from a raw `u64`.
  #[inline]
  pub const fn new(id: u64) -> Self {
    Self(id)
  }

  /// Returns the raw numeric request ID.
  #[inline]
  pub const fn get(self) -> u64 {
    self.0
  }
}

impl From<u64> for WsV2RpcId {
  #[inline]
  fn from(id: u64) -> Self {
    Self(id)
  }
}

impl From<WsV2RpcId> for u64 {
  #[inline]
  fn from(id: WsV2RpcId) -> Self {
    id.0
  }
}

impl fmt::Display for WsV2RpcId {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for WsV2RpcId {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, Self::Err> {
    s.parse::<u64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for WsV2RpcId {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u64(self.0)
    }
  }

  impl<'de> Deserialize<'de> for WsV2RpcId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct RpcIdVisitor;

      impl Visitor<'_> for RpcIdVisitor {
        type Value = WsV2RpcId;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a u64 JSON-RPC id or decimal numeric string")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(WsV2RpcId(value))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u64::try_from(value)
            .map(WsV2RpcId)
            .map_err(|_| E::custom(format_args!("negative JSON-RPC id `{value}`")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u64>()
            .map(WsV2RpcId)
            .map_err(|_| E::custom(format_args!("invalid numeric JSON-RPC id string `{value}`")))
        }
      }

      deserializer.deserialize_any(RpcIdVisitor)
    }
  }
};

/// Selector for WS v2 `scope: "orderbooks"` subscriptions.
///
/// Note that `rfq_only == true` is only valid when `depth == WsV2BookDepth::Full`.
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
pub struct WsV2OrderbooksSelector {
  /// Optional market filter (`None` subscribes to `all`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market: Option<MarketName>,
  /// Book depth (`"full"` or `"1"`).
  #[view(default(value = WsV2BookDepth::Full))]
  depth: WsV2BookDepth,
  /// Subscribe to the real resting RFQ book (only valid when `depth == Full`).
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  rfq_only: bool,
}

impl WsV2OrderbooksSelector {
  /// Returns `true` if the selector respects Extended's invariant that `rfqOnly` requires
  /// `depth == "full"`.
  #[inline]
  pub const fn is_valid(&self) -> bool {
    !(self.rfq_only && self.depth.is_top())
  }
}

/// Optional-market selector shared by WS v2 `trades` and `funding-rates` scopes.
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
pub struct WsV2MarketSelector {
  /// Optional market filter (`None` subscribes to `all`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market: Option<MarketName>,
}

/// Selector for WS v2 `scope: "prices"` subscriptions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV2PricesSelector {
  /// Price stream type (`"mark"` or `"index"`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  price_type: WsV2PriceType,
  /// Optional market filter (`None` subscribes to `all`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market: Option<MarketName>,
}

/// Selector for WS v2 `scope: "candles"` subscriptions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV2CandlesSelector {
  /// Candle price source (`"mark"`, `"index"`, or `"last"`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  candle_type: WsV2CandleType,
  /// Target market symbol.
  market: MarketName,
  /// ISO-8601 candle interval (`PT1M`, `PT5M`, ..., `P30D`).
  interval: CandleInterval,
}

/// Selector for WS v2 `scope: "account"` subscriptions (`{"account": <account_id>}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV2AccountSelector {
  /// Target Extended account identifier.
  account: AccountId,
}

/// Private account subscription parameters combining [`WsV2AccountSelector`] with the API key
/// passed inside WS v2 `params.apiKey`.
///
/// The `Debug` implementation redacts `api_key` so credentials are never printed to logs.
#[derive(Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct WsV2AccountSubscribeParams {
  /// Account selector (`{"account": <id>}`).
  selector: WsV2AccountSelector,
  /// API key for authenticating the private account subscription.
  #[view(new(into), get(const = false))]
  api_key: Utf8Bytes,
}

impl fmt::Debug for WsV2AccountSubscribeParams {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("WsV2AccountSubscribeParams")
      .field("selector", &self.selector)
      .field("api_key", &"[REDACTED]")
      .finish()
  }
}

/// Subscription parameter payload for WS v2 `method: "subscribe"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsV2SubscribeParams {
  /// L2 / BBO / RFQ order book stream (`scope: "orderbooks"`).
  Orderbooks(WsV2OrderbooksSelector),
  /// Public trade stream (`scope: "trades"`).
  Trades(WsV2MarketSelector),
  /// Perpetual funding rate stream (`scope: "funding-rates"`).
  FundingRates(WsV2MarketSelector),
  /// Mark or index price stream (`scope: "prices"`).
  Prices(WsV2PricesSelector),
  /// Candlestick stream (`scope: "candles"`).
  Candles(WsV2CandlesSelector),
  /// Authenticated private account stream (`scope: "account"`).
  Account(WsV2AccountSubscribeParams),
}

impl WsV2SubscribeParams {
  /// Returns the wire `"scope"` string for this subscription.
  #[inline]
  pub const fn scope(&self) -> &'static str {
    match self {
      Self::Orderbooks(_) => "orderbooks",
      Self::Trades(_) => "trades",
      Self::FundingRates(_) => "funding-rates",
      Self::Prices(_) => "prices",
      Self::Candles(_) => "candles",
      Self::Account(_) => "account",
    }
  }

  /// Derives the canonical Extended WS v2 topic subscription ID (for example,
  /// `"orderbooks.1.BTC-USD"`, `"orderbooks.BTC-USD.rfq"`, `"candles.last.BTC-USD.PT1M"`,
  /// or `"account.42"`).
  pub fn topic_id(&self) -> String {
    match self {
      Self::Orderbooks(sel) => {
        let market = sel.market().map_or("all", MarketName::as_str);
        match sel.depth() {
          WsV2BookDepth::Top => format!("orderbooks.1.{market}"),
          WsV2BookDepth::Full if sel.rfq_only() => format!("orderbooks.{market}.rfq"),
          WsV2BookDepth::Full => format!("orderbooks.{market}"),
        }
      }
      Self::Trades(sel) => {
        let market = sel.market().map_or("all", MarketName::as_str);
        format!("trades.{market}")
      }
      Self::FundingRates(sel) => {
        let market = sel.market().map_or("all", MarketName::as_str);
        format!("funding-rates.{market}")
      }
      Self::Prices(sel) => {
        let market = sel.market().map_or("all", MarketName::as_str);
        format!("prices.{}.{market}", sel.price_type().as_str())
      }
      Self::Candles(sel) => format!(
        "candles.{}.{}.{}",
        sel.candle_type().as_str(),
        sel.market().as_str(),
        sel.interval().as_str()
      ),
      Self::Account(params) => format!("account.{}", params.selector().account()),
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::utils::serde::BufferedValue;

  const SUBSCRIBE_SCOPES: &[&str] = &[
    "orderbooks",
    "trades",
    "funding-rates",
    "prices",
    "candles",
    "account",
  ];

  enum ParsedSelector {
    Orderbooks(WsV2OrderbooksSelector),
    Trades(WsV2MarketSelector),
    FundingRates(WsV2MarketSelector),
    Prices(WsV2PricesSelector),
    Candles(WsV2CandlesSelector),
    Account(WsV2AccountSelector),
  }

  fn decode_buffered_selector<E: DeError>(
    scope: &str,
    raw: BufferedValue,
  ) -> Result<ParsedSelector, E> {
    match scope {
      "orderbooks" => Ok(ParsedSelector::Orderbooks(raw.deserialize_into()?)),
      "trades" => Ok(ParsedSelector::Trades(raw.deserialize_into()?)),
      "funding-rates" => Ok(ParsedSelector::FundingRates(raw.deserialize_into()?)),
      "prices" => Ok(ParsedSelector::Prices(raw.deserialize_into()?)),
      "candles" => Ok(ParsedSelector::Candles(raw.deserialize_into()?)),
      "account" => Ok(ParsedSelector::Account(raw.deserialize_into()?)),
      other => Err(E::unknown_variant(other, SUBSCRIBE_SCOPES)),
    }
  }

  impl Serialize for WsV2SubscribeParams {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let len = if self.is_account() { 3 } else { 2 };
      let mut map = serializer.serialize_map(Some(len))?;
      map.serialize_entry("scope", self.scope())?;
      match self {
        Self::Orderbooks(sel) => map.serialize_entry("selector", sel)?,
        Self::Trades(sel) => map.serialize_entry("selector", sel)?,
        Self::FundingRates(sel) => map.serialize_entry("selector", sel)?,
        Self::Prices(sel) => map.serialize_entry("selector", sel)?,
        Self::Candles(sel) => map.serialize_entry("selector", sel)?,
        Self::Account(params) => {
          map.serialize_entry("selector", params.selector())?;
          map.serialize_entry("apiKey", params.api_key())?;
        }
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsV2SubscribeParams {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SubscribeParamsVisitor;

      impl<'de> Visitor<'de> for SubscribeParamsVisitor {
        type Value = WsV2SubscribeParams;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WS v2 subscribe params object with `scope` and `selector`")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut scope: Option<Utf8Bytes> = None;
          let mut selector: Option<ParsedSelector> = None;
          let mut raw_selector: Option<BufferedValue> = None;
          let mut api_key: Option<Utf8Bytes> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "scope" => {
                if scope.is_some() {
                  return Err(A::Error::duplicate_field("scope"));
                }
                scope = Some(map.next_value()?);
              }
              "selector" => {
                if selector.is_some() || raw_selector.is_some() {
                  return Err(A::Error::duplicate_field("selector"));
                }
                if let Some(ref sc) = scope {
                  let parsed = match sc.as_str() {
                    "orderbooks" => ParsedSelector::Orderbooks(map.next_value()?),
                    "trades" => ParsedSelector::Trades(map.next_value()?),
                    "funding-rates" => ParsedSelector::FundingRates(map.next_value()?),
                    "prices" => ParsedSelector::Prices(map.next_value()?),
                    "candles" => ParsedSelector::Candles(map.next_value()?),
                    "account" => ParsedSelector::Account(map.next_value()?),
                    other => {
                      return Err(A::Error::unknown_variant(other, SUBSCRIBE_SCOPES));
                    }
                  };
                  selector = Some(parsed);
                } else {
                  raw_selector = Some(map.next_value()?);
                }
              }
              "apiKey" => {
                if api_key.is_some() {
                  return Err(A::Error::duplicate_field("apiKey"));
                }
                api_key = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["scope", "selector", "apiKey"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let scope = scope.ok_or_else(|| A::Error::missing_field("scope"))?;
          let selector = match (selector, raw_selector) {
            (Some(sel), None) => sel,
            (None, Some(raw)) => decode_buffered_selector(scope.as_str(), raw)?,
            (None, None) => return Err(A::Error::missing_field("selector")),
            (Some(_), Some(_)) => unreachable!(),
          };
          match selector {
            ParsedSelector::Account(s) => {
              let api_key = api_key.ok_or_else(|| A::Error::missing_field("apiKey"))?;
              Ok(WsV2SubscribeParams::Account(
                WsV2AccountSubscribeParams::new(s, api_key),
              ))
            }
            other => {
              #[cfg(feature = "strict-serde")]
              if api_key.is_some() {
                return Err(A::Error::unknown_field("apiKey", &["scope", "selector"]));
              }
              #[cfg(not(feature = "strict-serde"))]
              let _ = api_key;
              match other {
                ParsedSelector::Orderbooks(s) => Ok(WsV2SubscribeParams::Orderbooks(s)),
                ParsedSelector::Trades(s) => Ok(WsV2SubscribeParams::Trades(s)),
                ParsedSelector::FundingRates(s) => Ok(WsV2SubscribeParams::FundingRates(s)),
                ParsedSelector::Prices(s) => Ok(WsV2SubscribeParams::Prices(s)),
                ParsedSelector::Candles(s) => Ok(WsV2SubscribeParams::Candles(s)),
                ParsedSelector::Account(_) => unreachable!(),
              }
            }
          }
        }
      }

      deserializer.deserialize_map(SubscribeParamsVisitor)
    }
  }
};

/// Unsubscription parameters for WS v2 `method: "unsubscribe"`.
///
/// Extended's `/stream.extended.exchange/v2/rpc` endpoint takes the exact same
/// `{"scope": ..., "selector": ...}` object for `unsubscribe` as for `subscribe`.
pub type WsV2UnsubscribeParams = WsV2SubscribeParams;

/// Typed JSON-RPC 2.0 request payload for [`WsV2Request`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsV2RequestParams {
  /// Subscribe to a topic (`method: "subscribe"`).
  Subscribe(WsV2SubscribeParams),
  /// Unsubscribe from a topic (`method: "unsubscribe"`).
  Unsubscribe(WsV2SubscribeParams),
  /// Application-level ping (`method: "ping"`).
  Ping,
  /// List active subscriptions (`method: "list-subscriptions"`).
  ListSubscriptions,
}

/// Client-to-server JSON-RPC 2.0 request frame on `/stream.extended.exchange/v2/rpc`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsV2Request {
  /// Client-chosen request correlation identifier.
  id: WsV2RpcId,
  /// Method and parameter payload.
  params: WsV2RequestParams,
}

impl WsV2Request {
  /// Creates a `subscribe` JSON-RPC request.
  #[inline]
  pub const fn subscribe(id: WsV2RpcId, params: WsV2SubscribeParams) -> Self {
    Self {
      id,
      params: WsV2RequestParams::Subscribe(params),
    }
  }

  /// Creates an `unsubscribe` JSON-RPC request matching `params`.
  #[inline]
  pub const fn unsubscribe(id: WsV2RpcId, params: WsV2SubscribeParams) -> Self {
    Self {
      id,
      params: WsV2RequestParams::Unsubscribe(params),
    }
  }

  /// Creates a `ping` JSON-RPC request.
  #[inline]
  pub const fn ping(id: WsV2RpcId) -> Self {
    Self {
      id,
      params: WsV2RequestParams::Ping,
    }
  }

  /// Creates a `list-subscriptions` JSON-RPC request.
  #[inline]
  pub const fn list_subscriptions(id: WsV2RpcId) -> Self {
    Self {
      id,
      params: WsV2RequestParams::ListSubscriptions,
    }
  }

  /// Returns the JSON-RPC method corresponding to this request.
  #[inline]
  pub const fn method(&self) -> WsV2Method {
    match &self.params {
      WsV2RequestParams::Subscribe(_) => WsV2Method::Subscribe,
      WsV2RequestParams::Unsubscribe(_) => WsV2Method::Unsubscribe,
      WsV2RequestParams::Ping => WsV2Method::Ping,
      WsV2RequestParams::ListSubscriptions => WsV2Method::ListSubscriptions,
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::{error::Empty, utils::serde::BufferedValue};

  fn decode_buffered_request_params<E: DeError>(
    method: WsV2Method,
    raw: BufferedValue,
  ) -> Result<WsV2RequestParams, E> {
    match method {
      WsV2Method::Subscribe => Ok(WsV2RequestParams::Subscribe(raw.deserialize_into()?)),
      WsV2Method::Unsubscribe => Ok(WsV2RequestParams::Unsubscribe(raw.deserialize_into()?)),
      WsV2Method::Ping => {
        let _: Empty = raw.deserialize_into()?;
        Ok(WsV2RequestParams::Ping)
      }
      WsV2Method::ListSubscriptions => {
        let _: Empty = raw.deserialize_into()?;
        Ok(WsV2RequestParams::ListSubscriptions)
      }
    }
  }

  impl Serialize for WsV2Request {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let has_params = matches!(
        self.params,
        WsV2RequestParams::Subscribe(_) | WsV2RequestParams::Unsubscribe(_)
      );
      let mut map = serializer.serialize_map(Some(if has_params { 4 } else { 3 }))?;
      map.serialize_entry("jsonrpc", "2.0")?;
      map.serialize_entry("id", &self.id)?;
      map.serialize_entry("method", &self.method())?;
      match &self.params {
        WsV2RequestParams::Subscribe(p) => map.serialize_entry("params", p)?,
        WsV2RequestParams::Unsubscribe(p) => map.serialize_entry("params", p)?,
        WsV2RequestParams::Ping | WsV2RequestParams::ListSubscriptions => {}
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsV2Request {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct RequestVisitor;

      impl<'de> Visitor<'de> for RequestVisitor {
        type Value = WsV2Request;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WS v2 JSON-RPC 2.0 request object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut jsonrpc: Option<Utf8Bytes> = None;
          let mut id: Option<WsV2RpcId> = None;
          let mut method: Option<WsV2Method> = None;
          let mut params: Option<WsV2RequestParams> = None;
          let mut raw_params: Option<BufferedValue> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "jsonrpc" => {
                if jsonrpc.is_some() {
                  return Err(A::Error::duplicate_field("jsonrpc"));
                }
                let version: Utf8Bytes = map.next_value()?;
                if version.as_str() != "2.0" {
                  return Err(A::Error::custom(format_args!(
                    "unsupported jsonrpc version `{version}` (expected \"2.0\")"
                  )));
                }
                jsonrpc = Some(version);
              }
              "id" => {
                if id.is_some() {
                  return Err(A::Error::duplicate_field("id"));
                }
                id = Some(map.next_value()?);
              }
              "method" => {
                if method.is_some() {
                  return Err(A::Error::duplicate_field("method"));
                }
                method = Some(map.next_value()?);
              }
              "params" => {
                if params.is_some() || raw_params.is_some() {
                  return Err(A::Error::duplicate_field("params"));
                }
                if let Some(m) = method {
                  let parsed = match m {
                    WsV2Method::Subscribe => WsV2RequestParams::Subscribe(map.next_value()?),
                    WsV2Method::Unsubscribe => WsV2RequestParams::Unsubscribe(map.next_value()?),
                    WsV2Method::Ping => {
                      let _: Empty = map.next_value()?;
                      WsV2RequestParams::Ping
                    }
                    WsV2Method::ListSubscriptions => {
                      let _: Empty = map.next_value()?;
                      WsV2RequestParams::ListSubscriptions
                    }
                  };
                  params = Some(parsed);
                } else {
                  raw_params = Some(map.next_value()?);
                }
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["jsonrpc", "id", "method", "params"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let _ = jsonrpc.ok_or_else(|| A::Error::missing_field("jsonrpc"))?;
          let id = id.ok_or_else(|| A::Error::missing_field("id"))?;
          let method = method.ok_or_else(|| A::Error::missing_field("method"))?;
          let params = match (method, params, raw_params) {
            (WsV2Method::Ping, None, None) => WsV2RequestParams::Ping,
            (WsV2Method::ListSubscriptions, None, None) => WsV2RequestParams::ListSubscriptions,
            (_, Some(p), None) => p,
            (m, None, Some(raw)) => decode_buffered_request_params(m, raw)?,
            (WsV2Method::Subscribe | WsV2Method::Unsubscribe, None, None) => {
              return Err(A::Error::missing_field("params"));
            }
            (_, Some(_), Some(_)) => unreachable!(),
          };

          Ok(WsV2Request { id, params })
        }
      }

      deserializer.deserialize_map(RequestVisitor)
    }
  }
};

/// Success result object inside [`WsV2Response`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV2RpcResult {
  /// Echoed JSON-RPC method (`subscribe`, `unsubscribe`, `ping`, `list-subscriptions`).
  method: WsV2Method,
  /// Execution status (`"OK"` or `"ERROR"`).
  status: ApiStatus,
  /// Canonical subscription topic ID acknowledged by `subscribe` / `unsubscribe`.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  subscription: Option<Utf8Bytes>,
  /// Active subscription topic IDs returned by `list-subscriptions`.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  subscriptions: Option<ThinVec<Utf8Bytes>>,
}

/// JSON-RPC 2.0 error object inside [`WsV2Response`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV2RpcError {
  /// Numeric RPC or Extended error code.
  code: ErrorCode,
  /// Human-readable error message.
  #[view(get(const = false))]
  message: Utf8Bytes,
}

#[cfg(feature = "serde")]
fn deserialize_rpc_id_or_default<'de, D: serde::Deserializer<'de>>(
  deserializer: D,
) -> Result<WsV2RpcId, D::Error> {
  Option::<WsV2RpcId>::deserialize(deserializer).map(Option::unwrap_or_default)
}

/// Server-to-client JSON-RPC 2.0 acknowledgement or error response on `/v2/rpc`.
///
/// Accepts stringified `"id": "1"` as returned by Extended's production server, numeric `"id": 1`,
/// and omitted or `null` `"id"` (defaulting to `WsV2RpcId(0)`) on JSON-RPC parse errors (`-32700`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV2Response {
  /// JSON-RPC protocol version (`"2.0"`).
  #[view(get(const = false))]
  jsonrpc: Utf8Bytes,
  /// Correlated request identifier (deserializes `"1"`, `1`, or omitted/`null` -> `0`).
  #[cfg_attr(
    feature = "serde",
    serde(default, deserialize_with = "deserialize_rpc_id_or_default")
  )]
  id: WsV2RpcId,
  /// Present on successful RPC calls.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  result: Option<WsV2RpcResult>,
  /// Present when the RPC call failed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<WsV2RpcError>,
}

impl WsV2Response {
  /// Returns `true` if `result` is present with `ApiStatus::Ok` and `error` is `None`.
  #[inline]
  pub const fn is_ok(&self) -> bool {
    match (&self.result, &self.error) {
      (Some(res), None) => res.status.is_ok(),
      _ => false,
    }
  }

  /// Returns `true` if `error` is present or `result.status` is `ApiStatus::Error`.
  #[inline]
  pub const fn is_error(&self) -> bool {
    !self.is_ok()
  }
}

/// Generic multiplexed push envelope on WS v2 `/stream.extended.exchange/v2/rpc`.
///
/// Connection-level `seq` starts at **`0`** (unlike WS v1 which starts at `1`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsV2PushEnvelope<T> {
  /// Namespaced event type (for example, `"ORDERBOOKS.SNAPSHOT"`, `"ACCOUNT.ORDER"`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  event_type: WsV2EventType,
  /// Event payload (`None` if server pushed an error frame).
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
  /// Optional error message (`null` or omitted on normal pushes).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<Utf8Bytes>,
  /// Server publish timestamp in Unix milliseconds.
  ts: TimestampMs,
  /// Connection-level monotonic sequence number starting at `0`.
  seq: u64,
  /// Topic subscription ID that produced this event.
  #[view(get(const = false))]
  subscription: Utf8Bytes,
  /// Snapshot flag present on `ACCOUNT.*` events.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_snapshot: Option<bool>,
  /// Optional upstream event identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  source_event_id: Option<i64>,
}

impl<T> WsV2PushEnvelope<T> {
  /// Consumes the envelope and returns its inner payload, if present.
  #[inline]
  pub fn into_data(self) -> Option<T> {
    self.data
  }
}

/// Typed `ACCOUNT.*` payload delivered on WS v2 `scope: "account"` subscriptions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsV2AccountPayload {
  /// Perpetual position update batch (`"ACCOUNT.POSITION"`).
  Position(WsAccountPositionsData),
  /// Order lifecycle update batch (`"ACCOUNT.ORDER"`).
  Order(WsAccountOrdersData),
  /// Account fill batch (`"ACCOUNT.TRADE"`).
  Trade(WsAccountTradesData),
  /// Collateral balance snapshot (`"ACCOUNT.BALANCE"`).
  Balance(Box<WsAccountBalanceData>),
  /// Spot asset holdings batch (`"ACCOUNT.SPOT_BALANCE"`).
  SpotBalance(WsAccountSpotBalancesData),
  /// Deposit status update (`"ACCOUNT.DEPOSIT"`).
  Deposit(Box<DepositStatusUpdate>),
  /// Withdrawal status update (`"ACCOUNT.WITHDRAWAL"`).
  Withdrawal(Box<WithdrawalStatusUpdate>),
}

impl WsV2AccountPayload {
  /// Returns the WS v2 namespaced `"type"` string for this account event.
  #[inline]
  pub const fn wire_type(&self) -> &'static str {
    match self {
      Self::Position(_) => "ACCOUNT.POSITION",
      Self::Order(_) => "ACCOUNT.ORDER",
      Self::Trade(_) => "ACCOUNT.TRADE",
      Self::Balance(_) => "ACCOUNT.BALANCE",
      Self::SpotBalance(_) => "ACCOUNT.SPOT_BALANCE",
      Self::Deposit(_) => "ACCOUNT.DEPOSIT",
      Self::Withdrawal(_) => "ACCOUNT.WITHDRAWAL",
    }
  }
}

/// Complete WS v2 `ACCOUNT.*` push frame combining [`WsV2AccountPayload`] with `isSnapshot` and
/// multiplexed envelope metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct WsV2AccountMessage {
  /// Typed account event payload.
  payload: WsV2AccountPayload,
  /// `true` on initial subscription state snapshots; `false` on incremental pushes.
  is_snapshot: bool,
  /// Server publish timestamp in Unix milliseconds.
  ts: TimestampMs,
  /// Connection-level monotonic sequence number starting at `0`.
  seq: u64,
  /// Topic subscription ID (for example, `"account.42"`).
  #[view(get(const = false))]
  subscription: Utf8Bytes,
  /// Optional error detail.
  #[view(get(const = false))]
  error: Option<Utf8Bytes>,
  /// Optional upstream event identifier.
  source_event_id: Option<i64>,
}

#[cfg(feature = "serde")]
const _: () = {
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::{
    rest::{
      account::{Balance, Position, SpotBalance},
      order::{AccountTrade, Order},
    },
    utils::serde::BufferedValue,
  };

  const ACCOUNT_V2_VARIANTS: &[&str] = &[
    "ACCOUNT.POSITION",
    "ACCOUNT.ORDER",
    "ACCOUNT.TRADE",
    "ACCOUNT.BALANCE",
    "ACCOUNT.SPOT_BALANCE",
    "ACCOUNT.DEPOSIT",
    "ACCOUNT.WITHDRAWAL",
  ];

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WireV2Positions {
    #[serde(default)]
    is_snapshot: Option<bool>,
    positions: ThinVec<Position>,
  }

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WireV2Orders {
    #[serde(default)]
    is_snapshot: Option<bool>,
    orders: ThinVec<Order>,
  }

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WireV2Trades {
    #[serde(default)]
    is_snapshot: Option<bool>,
    trades: ThinVec<AccountTrade>,
  }

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WireV2Balance {
    #[serde(default)]
    is_snapshot: Option<bool>,
    balance: Balance,
  }

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WireV2SpotBalances {
    #[serde(default)]
    is_snapshot: Option<bool>,
    spot_balances: ThinVec<SpotBalance>,
  }

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WrappedV2Deposit {
    #[serde(default)]
    is_snapshot: Option<bool>,
    deposit: DepositStatusUpdate,
  }

  #[derive(Deserialize)]
  #[serde(untagged)]
  enum WireV2Deposit {
    Wrapped(WrappedV2Deposit),
    Flat(DepositStatusUpdate),
  }

  #[derive(Deserialize)]
  #[serde(rename_all = "camelCase")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct WrappedV2Withdrawal {
    #[serde(default)]
    is_snapshot: Option<bool>,
    withdrawal: WithdrawalStatusUpdate,
  }

  #[derive(Deserialize)]
  #[serde(untagged)]
  enum WireV2Withdrawal {
    Wrapped(WrappedV2Withdrawal),
    Flat(WithdrawalStatusUpdate),
  }

  fn decode_buffered_account_payload<E: DeError>(
    tag: &str,
    raw: BufferedValue,
  ) -> Result<(WsV2AccountPayload, Option<bool>), E> {
    match tag {
      "ACCOUNT.POSITION" => {
        let w: WireV2Positions = raw.deserialize_into()?;
        Ok((
          WsV2AccountPayload::Position(WsAccountPositionsData::new(w.positions)),
          w.is_snapshot,
        ))
      }
      "ACCOUNT.ORDER" => {
        let w: WireV2Orders = raw.deserialize_into()?;
        Ok((
          WsV2AccountPayload::Order(WsAccountOrdersData::new(w.orders)),
          w.is_snapshot,
        ))
      }
      "ACCOUNT.TRADE" => {
        let w: WireV2Trades = raw.deserialize_into()?;
        Ok((
          WsV2AccountPayload::Trade(WsAccountTradesData::new(w.trades)),
          w.is_snapshot,
        ))
      }
      "ACCOUNT.BALANCE" => {
        let w: WireV2Balance = raw.deserialize_into()?;
        Ok((
          WsV2AccountPayload::Balance(Box::new(WsAccountBalanceData::new(w.balance))),
          w.is_snapshot,
        ))
      }
      "ACCOUNT.SPOT_BALANCE" => {
        let w: WireV2SpotBalances = raw.deserialize_into()?;
        Ok((
          WsV2AccountPayload::SpotBalance(WsAccountSpotBalancesData::new(w.spot_balances)),
          w.is_snapshot,
        ))
      }
      "ACCOUNT.DEPOSIT" => match raw.deserialize_into::<WireV2Deposit, E>()? {
        WireV2Deposit::Wrapped(w) => Ok((
          WsV2AccountPayload::Deposit(Box::new(w.deposit)),
          w.is_snapshot,
        )),
        WireV2Deposit::Flat(d) => Ok((WsV2AccountPayload::Deposit(Box::new(d)), None)),
      },
      "ACCOUNT.WITHDRAWAL" => match raw.deserialize_into::<WireV2Withdrawal, E>()? {
        WireV2Withdrawal::Wrapped(w) => Ok((
          WsV2AccountPayload::Withdrawal(Box::new(w.withdrawal)),
          w.is_snapshot,
        )),
        WireV2Withdrawal::Flat(d) => Ok((WsV2AccountPayload::Withdrawal(Box::new(d)), None)),
      },
      other => Err(E::unknown_variant(other, ACCOUNT_V2_VARIANTS)),
    }
  }

  impl Serialize for WsV2AccountMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut len = 6;
      if self.error.is_some() {
        len += 1;
      }
      if self.source_event_id.is_some() {
        len += 1;
      }
      let mut map = serializer.serialize_map(Some(len))?;
      map.serialize_entry("type", self.payload.wire_type())?;
      match &self.payload {
        WsV2AccountPayload::Position(v) => map.serialize_entry("data", v)?,
        WsV2AccountPayload::Order(v) => map.serialize_entry("data", v)?,
        WsV2AccountPayload::Trade(v) => map.serialize_entry("data", v)?,
        WsV2AccountPayload::Balance(v) => map.serialize_entry("data", v)?,
        WsV2AccountPayload::SpotBalance(v) => map.serialize_entry("data", v)?,
        WsV2AccountPayload::Deposit(v) => map.serialize_entry("data", v)?,
        WsV2AccountPayload::Withdrawal(v) => map.serialize_entry("data", v)?,
      }
      map.serialize_entry("isSnapshot", &self.is_snapshot)?;
      map.serialize_entry("ts", &self.ts)?;
      map.serialize_entry("seq", &self.seq)?;
      map.serialize_entry("subscription", self.subscription.as_str())?;
      if let Some(ref error) = self.error {
        map.serialize_entry("error", error.as_str())?;
      }
      if let Some(source_event_id) = self.source_event_id {
        map.serialize_entry("sourceEventId", &source_event_id)?;
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsV2AccountMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct AccountPushVisitor;

      impl<'de> Visitor<'de> for AccountPushVisitor {
        type Value = WsV2AccountMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WS v2 ACCOUNT.* push event object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<Utf8Bytes> = None;
          let mut payload: Option<WsV2AccountPayload> = None;
          let mut inner_is_snapshot: Option<bool> = None;
          let mut raw_data: Option<BufferedValue> = None;
          let mut is_snapshot: Option<bool> = None;
          let mut ts: Option<TimestampMs> = None;
          let mut seq: Option<u64> = None;
          let mut subscription: Option<Utf8Bytes> = None;
          let mut error: Option<Option<Utf8Bytes>> = None;
          let mut source_event_id: Option<Option<i64>> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if kind.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                kind = Some(map.next_value()?);
              }
              "data" => {
                if payload.is_some() || raw_data.is_some() {
                  return Err(A::Error::duplicate_field("data"));
                }
                if let Some(ref tag) = kind {
                  let (parsed, nested_snap) = match tag.as_str() {
                    "ACCOUNT.POSITION" => {
                      let w: WireV2Positions = map.next_value()?;
                      (
                        WsV2AccountPayload::Position(WsAccountPositionsData::new(w.positions)),
                        w.is_snapshot,
                      )
                    }
                    "ACCOUNT.ORDER" => {
                      let w: WireV2Orders = map.next_value()?;
                      (
                        WsV2AccountPayload::Order(WsAccountOrdersData::new(w.orders)),
                        w.is_snapshot,
                      )
                    }
                    "ACCOUNT.TRADE" => {
                      let w: WireV2Trades = map.next_value()?;
                      (
                        WsV2AccountPayload::Trade(WsAccountTradesData::new(w.trades)),
                        w.is_snapshot,
                      )
                    }
                    "ACCOUNT.BALANCE" => {
                      let w: WireV2Balance = map.next_value()?;
                      (
                        WsV2AccountPayload::Balance(Box::new(WsAccountBalanceData::new(w.balance))),
                        w.is_snapshot,
                      )
                    }
                    "ACCOUNT.SPOT_BALANCE" => {
                      let w: WireV2SpotBalances = map.next_value()?;
                      (
                        WsV2AccountPayload::SpotBalance(WsAccountSpotBalancesData::new(
                          w.spot_balances,
                        )),
                        w.is_snapshot,
                      )
                    }
                    "ACCOUNT.DEPOSIT" => match map.next_value::<WireV2Deposit>()? {
                      WireV2Deposit::Wrapped(w) => (
                        WsV2AccountPayload::Deposit(Box::new(w.deposit)),
                        w.is_snapshot,
                      ),
                      WireV2Deposit::Flat(d) => (WsV2AccountPayload::Deposit(Box::new(d)), None),
                    },
                    "ACCOUNT.WITHDRAWAL" => match map.next_value::<WireV2Withdrawal>()? {
                      WireV2Withdrawal::Wrapped(w) => (
                        WsV2AccountPayload::Withdrawal(Box::new(w.withdrawal)),
                        w.is_snapshot,
                      ),
                      WireV2Withdrawal::Flat(d) => {
                        (WsV2AccountPayload::Withdrawal(Box::new(d)), None)
                      }
                    },
                    other => {
                      return Err(A::Error::unknown_variant(other, ACCOUNT_V2_VARIANTS));
                    }
                  };
                  payload = Some(parsed);
                  inner_is_snapshot = nested_snap;
                } else {
                  raw_data = Some(map.next_value()?);
                }
              }
              "isSnapshot" => {
                if is_snapshot.is_some() {
                  return Err(A::Error::duplicate_field("isSnapshot"));
                }
                is_snapshot = Some(map.next_value()?);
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
              "subscription" => {
                if subscription.is_some() {
                  return Err(A::Error::duplicate_field("subscription"));
                }
                subscription = Some(map.next_value()?);
              }
              "error" => {
                if error.is_some() {
                  return Err(A::Error::duplicate_field("error"));
                }
                error = Some(map.next_value()?);
              }
              "sourceEventId" => {
                if source_event_id.is_some() {
                  return Err(A::Error::duplicate_field("sourceEventId"));
                }
                source_event_id = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &[
                    "type",
                    "data",
                    "isSnapshot",
                    "ts",
                    "seq",
                    "subscription",
                    "error",
                    "sourceEventId",
                  ],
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
          let (payload, nested_snap) = match (payload, raw_data) {
            (Some(p), None) => (p, inner_is_snapshot),
            (None, Some(raw)) => decode_buffered_account_payload(kind.as_str(), raw)?,
            (None, None) => return Err(A::Error::missing_field("data")),
            (Some(_), Some(_)) => unreachable!(),
          };
          let is_snapshot = is_snapshot
            .or(nested_snap)
            .ok_or_else(|| A::Error::missing_field("isSnapshot"))?;
          let ts = ts.ok_or_else(|| A::Error::missing_field("ts"))?;
          let seq = seq.ok_or_else(|| A::Error::missing_field("seq"))?;
          let subscription = subscription.ok_or_else(|| A::Error::missing_field("subscription"))?;

          Ok(WsV2AccountMessage {
            payload,
            is_snapshot,
            ts,
            seq,
            subscription,
            error: error.flatten(),
            source_event_id: source_event_id.flatten(),
          })
        }
      }

      deserializer.deserialize_map(AccountPushVisitor)
    }
  }
};
