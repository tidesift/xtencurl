#![cfg(all(feature = "std", feature = "serde"))]

use core::{borrow::Borrow, ops::Deref, str::FromStr, time::Duration};

use xtencurl_types::{
  AccountId, AccountStatus, ApiError, ApiResponse, ApiStatus, AssetId, AssetName,
  AssetOperationStatus, AssetOperationType, BuilderId, CandleInterval, CandleType, ClientId,
  Cursor, Decimal, DepositStatus, Empty, EnvelopeError, ErrorCode, EvmAddress, ExternalOrderId,
  MarketName, MarketStatus, MarketType, Nonce, OpenInterestInterval, OrderId, OrderPriceType,
  OrderSortBy, OrderStatus, OrderStatusReason, OrderTpslType, OrderType, Pagination, PositionSide,
  ReferenceMarket, SelfTradeProtectionLevel, Side, StarkFeltHex, ThinVec, TimeInForce, TimestampMs,
  TimestampSec, TradeId, TradeType, TradingHours, TriggerDirection, TriggerPriceType, Utf8Bytes,
  VaultId, WithdrawalStatus, WsOrderBookEventType, WsV1EventType, WsV2BookDepth, WsV2CandleType,
  WsV2EventType, WsV2Method, WsV2PriceType,
  error::{
    InvalidBuilderFeeError, InvalidEvmAddressError, InvalidNonceError, InvalidStarkFeltError,
    ParseEnumError,
  },
  rest::{
    account::{AccountInfo, AssetOperation},
    builder::BuilderConfig,
    info::TradingConfig,
    order::{NewOrderRequest, StarkSettlement},
    transfer::TransferRequest,
  },
  ws::{
    v1::{WsV1AccountMessage, WsV1CandlesStream, WsV1Envelope, WsV1OrderbooksStream, WsV1Stream},
    v2::{
      WsV2AccountMessage, WsV2AccountSelector, WsV2AccountSubscribeParams, WsV2CandlesSelector,
      WsV2MarketSelector, WsV2OrderbooksSelector, WsV2PricesSelector, WsV2PushEnvelope,
      WsV2Request, WsV2Response, WsV2RpcId, WsV2SubscribeParams,
    },
  },
};

fn check_str_eq<E>(variant: &E, wire: &'static str)
where
  E: PartialEq<str> + PartialEq<&'static str>,
  str: PartialEq<E>,
  for<'a> &'a str: PartialEq<E>,
{
  assert!(*variant == *wire);
  assert!(*variant == wire);
  assert!(*wire == *variant);
  assert!(wire == *variant);
}

fn check_closed_enum<E>(cases: &[(&'static str, E)], invalid: &'static str)
where
  E: Copy
    + Eq
    + core::fmt::Debug
    + core::fmt::Display
    + FromStr
    + TryFrom<&'static str>
    + TryFrom<Utf8Bytes>
    + TryFrom<String>
    + AsRef<str>
    + PartialEq<str>
    + PartialEq<&'static str>
    + serde::Serialize
    + serde::de::DeserializeOwned,
  str: PartialEq<E>,
  for<'a> &'a str: PartialEq<E>,
{
  for &(wire, variant) in cases {
    assert_eq!(E::from_str(wire).ok(), Some(variant));
    assert_eq!(E::try_from(wire).ok(), Some(variant));
    assert_eq!(
      E::try_from(Utf8Bytes::copy_from_str(wire)).ok(),
      Some(variant)
    );
    assert_eq!(E::try_from(String::from(wire)).ok(), Some(variant));
    let as_s: &str = variant.as_ref();
    assert_eq!(as_s.as_bytes(), wire.as_bytes());
    assert_eq!(variant.to_string(), wire);
    check_str_eq(&variant, wire);

    let json = serde_json::to_string(&variant).unwrap();
    assert_eq!(json, format!("\"{wire}\""));
    let decoded: E = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, variant);
  }
  assert!(E::from_str(invalid).is_err());
  assert!(E::try_from(invalid).is_err());
  assert!(E::try_from(Utf8Bytes::copy_from_str(invalid)).is_err());
  assert!(E::try_from(String::from(invalid)).is_err());
  assert!(serde_json::from_str::<E>(&format!("\"{invalid}\"")).is_err());
}

fn check_open_enum<E>(cases: &[(&'static str, E)], unknown: &'static str)
where
  E: Clone
    + Eq
    + core::fmt::Debug
    + core::fmt::Display
    + FromStr
    + From<&'static str>
    + From<Utf8Bytes>
    + From<String>
    + AsRef<str>
    + PartialEq<str>
    + PartialEq<&'static str>
    + serde::Serialize
    + serde::de::DeserializeOwned,
  str: PartialEq<E>,
  for<'a> &'a str: PartialEq<E>,
{
  for (wire, variant) in cases {
    assert_eq!(E::from(*wire), *variant);
    assert_eq!(E::from(Utf8Bytes::copy_from_str(wire)), *variant);
    assert_eq!(E::from(String::from(*wire)), *variant);
    assert_eq!(E::from_str(wire).ok(), Some(variant.clone()));
    let as_s: &str = variant.as_ref();
    assert_eq!(as_s.as_bytes(), wire.as_bytes());
    assert_eq!(variant.to_string(), *wire);
    check_str_eq(variant, wire);

    let json = serde_json::to_string(variant).unwrap();
    assert_eq!(json, format!("\"{wire}\""));
    let from_str_de: E = serde_json::from_str(&json).unwrap();
    assert_eq!(from_str_de, *variant);
    // Also exercise `visit_string` via owned serde_json::Value.
    let from_val: E =
      serde_json::from_value(serde_json::Value::String((*wire).to_owned())).unwrap();
    assert_eq!(from_val, *variant);
  }

  let unk_ref = E::from(unknown);
  let unk_utf8 = E::from(Utf8Bytes::copy_from_str(unknown));
  let unk_str = E::from(String::from(unknown));
  assert_eq!(unk_ref, unk_utf8);
  assert_eq!(unk_ref, unk_str);
  let unk_s: &str = unk_ref.as_ref();
  assert_eq!(unk_s.as_bytes(), unknown.as_bytes());
  assert_eq!(unk_ref.to_string(), unknown);
  assert_eq!(
    serde_json::to_string(&unk_ref).unwrap(),
    format!("\"{unknown}\"")
  );

  let from_str_unk = serde_json::from_str::<E>(&format!("\"{unknown}\""));
  let from_val_unk = serde_json::from_value::<E>(serde_json::Value::String(unknown.to_owned()));
  #[cfg(feature = "strict-serde")]
  {
    assert!(from_str_unk.is_err());
    assert!(from_val_unk.is_err());
  }
  #[cfg(not(feature = "strict-serde"))]
  {
    assert_eq!(from_str_unk.unwrap(), unk_ref);
    assert_eq!(from_val_unk.unwrap(), unk_ref);
  }
}

#[test]
fn closed_enums_exhaustive_traits_and_serde() {
  check_closed_enum(&[("OK", ApiStatus::Ok), ("ERROR", ApiStatus::Error)], "BAD");
  check_closed_enum(&[("BUY", Side::Buy), ("SELL", Side::Sell)], "HOLD");
  check_closed_enum(
    &[("LONG", PositionSide::Long), ("SHORT", PositionSide::Short)],
    "FLAT",
  );
  check_closed_enum(
    &[
      ("GTT", TimeInForce::Gtt),
      ("IOC", TimeInForce::Ioc),
      ("TOB", TimeInForce::Tob),
      ("FOK", TimeInForce::Fok),
    ],
    "GTC",
  );
  check_closed_enum(
    &[
      ("DISABLED", SelfTradeProtectionLevel::Disabled),
      ("ACCOUNT", SelfTradeProtectionLevel::Account),
      ("CLIENT", SelfTradeProtectionLevel::Client),
    ],
    "GLOBAL",
  );
  check_closed_enum(
    &[
      ("ORDER", OrderTpslType::Order),
      ("POSITION", OrderTpslType::Position),
    ],
    "ACCOUNT",
  );
  check_closed_enum(
    &[
      ("UP", TriggerDirection::Up),
      ("DOWN", TriggerDirection::Down),
    ],
    "SIDEWAYS",
  );
  check_closed_enum(
    &[
      ("MARKET", OrderPriceType::Market),
      ("LIMIT", OrderPriceType::Limit),
    ],
    "MID",
  );
  check_closed_enum(
    &[
      ("ID", OrderSortBy::Id),
      ("UPDATED_AT", OrderSortBy::UpdatedAt),
    ],
    "CREATED_AT",
  );
  check_closed_enum(
    &[
      ("trades", CandleType::Trades),
      ("mark-prices", CandleType::MarkPrices),
      ("index-prices", CandleType::IndexPrices),
    ],
    "last",
  );
  check_closed_enum(
    &[
      ("PT1H", OpenInterestInterval::Pt1h),
      ("P1D", OpenInterestInterval::P1d),
    ],
    "P1H",
  );
  assert_eq!(
    OpenInterestInterval::P1d.as_duration(),
    Duration::from_secs(86_400)
  );
  check_closed_enum(
    &[
      ("PT1M", CandleInterval::Pt1m),
      ("PT5M", CandleInterval::Pt5m),
      ("PT15M", CandleInterval::Pt15m),
      ("PT30M", CandleInterval::Pt30m),
      ("PT1H", CandleInterval::Pt1h),
      ("PT2H", CandleInterval::Pt2h),
      ("PT4H", CandleInterval::Pt4h),
      ("PT8H", CandleInterval::Pt8h),
      ("PT12H", CandleInterval::Pt12h),
      ("P1D", CandleInterval::P1d),
      ("P7D", CandleInterval::P7d),
      ("P30D", CandleInterval::P30d),
    ],
    "PT2M",
  );
  check_closed_enum(
    &[("full", WsV2BookDepth::Full), ("1", WsV2BookDepth::Top)],
    "5",
  );
  check_closed_enum(
    &[
      ("mark", WsV2PriceType::Mark),
      ("index", WsV2PriceType::Index),
    ],
    "last",
  );
  check_closed_enum(
    &[
      ("mark", WsV2CandleType::Mark),
      ("index", WsV2CandleType::Index),
      ("last", WsV2CandleType::Last),
    ],
    "trades",
  );
  check_closed_enum(
    &[
      ("subscribe", WsV2Method::Subscribe),
      ("unsubscribe", WsV2Method::Unsubscribe),
      ("ping", WsV2Method::Ping),
      ("list-subscriptions", WsV2Method::ListSubscriptions),
    ],
    "pong",
  );
}

#[test]
fn open_enums_exhaustive_variants_and_serde() {
  check_open_enum(
    &[
      ("PERPETUAL", MarketType::Perpetual),
      ("SPOT", MarketType::Spot),
    ],
    "FUTURE_UNKNOWN",
  );
  check_open_enum(
    &[
      ("ACTIVE", MarketStatus::Active),
      ("REDUCE_ONLY", MarketStatus::ReduceOnly),
      ("DELISTED", MarketStatus::Delisted),
      ("PRELISTED", MarketStatus::Prelisted),
      ("DISABLED", MarketStatus::Disabled),
      ("REDUCE_ONLY_OI", MarketStatus::ReduceOnlyOi),
      ("PAUSED", MarketStatus::Paused),
    ],
    "HALTED",
  );
  check_open_enum(
    &[
      ("CONTINUOUS", TradingHours::Continuous),
      ("WEEKDAYS", TradingHours::Weekdays),
      ("NO_OVERNIGHT", TradingHours::NoOvernight),
      ("REGULAR", TradingHours::Regular),
    ],
    "HOLIDAY",
  );
  check_open_enum(
    &[
      ("null", ReferenceMarket::None),
      ("always_open", ReferenceMarket::AlwaysOpen),
      ("commodity_cme", ReferenceMarket::CommodityCme),
      ("fx", ReferenceMarket::Fx),
      ("jp_equity", ReferenceMarket::JpEquity),
      ("kr_equity", ReferenceMarket::KrEquity),
      ("us_equity", ReferenceMarket::UsEquity),
      ("us_index_fut", ReferenceMarket::UsIndexFut),
    ],
    "uk_equity",
  );
  check_open_enum(
    &[
      ("LIMIT", OrderType::Limit),
      ("MARKET", OrderType::Market),
      ("CONDITIONAL", OrderType::Conditional),
      ("TPSL", OrderType::Tpsl),
      ("TWAP", OrderType::Twap),
    ],
    "ICEBERG",
  );
  check_open_enum(
    &[
      ("UNKNOWN", OrderStatus::Unknown),
      ("NEW", OrderStatus::New),
      ("UNTRIGGERED", OrderStatus::Untriggered),
      ("PARTIALLY_FILLED", OrderStatus::PartiallyFilled),
      ("FILLED", OrderStatus::Filled),
      ("CANCELLED", OrderStatus::Cancelled),
      ("EXPIRED", OrderStatus::Expired),
      ("REJECTED", OrderStatus::Rejected),
    ],
    "PENDING",
  );
  check_open_enum(
    &[
      ("UNKNOWN", OrderStatusReason::Unknown),
      ("NONE", OrderStatusReason::None),
      ("UNKNOWN_MARKET", OrderStatusReason::UnknownMarket),
      ("DISABLED_MARKET", OrderStatusReason::DisabledMarket),
      ("NOT_ENOUGH_FUNDS", OrderStatusReason::NotEnoughFunds),
      ("NO_LIQUIDITY", OrderStatusReason::NoLiquidity),
      ("INVALID_FEE", OrderStatusReason::InvalidFee),
      ("INVALID_QTY", OrderStatusReason::InvalidQty),
      ("INVALID_PRICE", OrderStatusReason::InvalidPrice),
      ("INVALID_VALUE", OrderStatusReason::InvalidValue),
      ("UNKNOWN_ACCOUNT", OrderStatusReason::UnknownAccount),
      (
        "SELF_TRADE_PROTECTION",
        OrderStatusReason::SelfTradeProtection,
      ),
      ("POST_ONLY_FAILED", OrderStatusReason::PostOnlyFailed),
      ("REDUCE_ONLY_FAILED", OrderStatusReason::ReduceOnlyFailed),
      ("INVALID_EXPIRE_TIME", OrderStatusReason::InvalidExpireTime),
      (
        "POSITION_TPSL_CONFLICT",
        OrderStatusReason::PositionTpslConflict,
      ),
      ("INVALID_LEVERAGE", OrderStatusReason::InvalidLeverage),
      ("PREV_ORDER_NOT_FOUND", OrderStatusReason::PrevOrderNotFound),
      (
        "PREV_ORDER_TRIGGERED",
        OrderStatusReason::PrevOrderTriggered,
      ),
      (
        "TPSL_OTHER_SIDE_FILLED",
        OrderStatusReason::TpslOtherSideFilled,
      ),
      ("PREV_ORDER_CONFLICT", OrderStatusReason::PrevOrderConflict),
      ("ORDER_REPLACED", OrderStatusReason::OrderReplaced),
      ("POST_ONLY_MODE", OrderStatusReason::PostOnlyMode),
      ("REDUCE_ONLY_MODE", OrderStatusReason::ReduceOnlyMode),
      ("TRADING_OFF_MODE", OrderStatusReason::TradingOffMode),
    ],
    "SOME_NEW_REASON",
  );
  check_open_enum(
    &[
      ("UNKNOWN", TriggerPriceType::Unknown),
      ("MARK", TriggerPriceType::Mark),
      ("INDEX", TriggerPriceType::Index),
      ("LAST", TriggerPriceType::Last),
      ("MID", TriggerPriceType::Mid),
    ],
    "ORACLE",
  );
  check_open_enum(
    &[
      ("TRADE", TradeType::Trade),
      ("LIQUIDATION", TradeType::Liquidation),
      ("DELEVERAGE", TradeType::Deleverage),
    ],
    "SETTLEMENT",
  );
  check_open_enum(
    &[
      ("CREATED", DepositStatus::Created),
      ("PROCESSED", DepositStatus::Processed),
      ("REJECTED", DepositStatus::Rejected),
    ],
    "PENDING_DEPOSIT",
  );
  check_open_enum(
    &[
      ("CREATED", WithdrawalStatus::Created),
      ("IN_PROGRESS", WithdrawalStatus::InProgress),
      ("READY_FOR_CLAIM", WithdrawalStatus::ReadyForClaim),
      ("COMPLETED", WithdrawalStatus::Completed),
      ("REJECTED", WithdrawalStatus::Rejected),
    ],
    "EXPIRED_WD",
  );
  check_open_enum(
    &[
      ("DEPOSIT", AssetOperationType::Deposit),
      ("WITHDRAWAL", AssetOperationType::Withdrawal),
      ("TRANSFER", AssetOperationType::Transfer),
      ("FAST_WITHDRAWAL", AssetOperationType::FastWithdrawal),
      ("SLOW_WITHDRAWAL", AssetOperationType::SlowWithdrawal),
      ("CLAIM", AssetOperationType::Claim),
    ],
    "AIRDROP",
  );
  check_open_enum(
    &[
      ("UNKNOWN", AssetOperationStatus::Unknown),
      ("CREATED", AssetOperationStatus::Created),
      ("IN_PROGRESS", AssetOperationStatus::InProgress),
      ("READY_FOR_CLAIM", AssetOperationStatus::ReadyForClaim),
      ("COMPLETED", AssetOperationStatus::Completed),
      ("PROCESSED", AssetOperationStatus::Processed),
      ("REJECTED", AssetOperationStatus::Rejected),
    ],
    "QUEUED",
  );
  check_open_enum(
    &[
      ("ACTIVE", AccountStatus::Active),
      ("FROZEN", AccountStatus::Frozen),
      ("SUSPENDED", AccountStatus::Suspended),
    ],
    "CLOSED",
  );
  check_open_enum(
    &[
      ("SNAPSHOT", WsOrderBookEventType::Snapshot),
      ("DELTA", WsOrderBookEventType::Delta),
    ],
    "RESET",
  );
  check_open_enum(
    &[
      ("SNAPSHOT", WsV1EventType::Snapshot),
      ("DELTA", WsV1EventType::Delta),
      ("MP", WsV1EventType::Mp),
      ("IP", WsV1EventType::Ip),
      ("ORDER", WsV1EventType::Order),
      ("TRADE", WsV1EventType::Trade),
      ("BALANCE", WsV1EventType::Balance),
      ("POSITION", WsV1EventType::Position),
      ("SPOT_BALANCE", WsV1EventType::SpotBalance),
      ("DEPOSIT", WsV1EventType::Deposit),
      ("WITHDRAWAL", WsV1EventType::Withdrawal),
    ],
    "FUTURE_V1",
  );
  check_open_enum(
    &[
      ("ORDERBOOKS.SNAPSHOT", WsV2EventType::OrderbooksSnapshot),
      ("ORDERBOOKS.DELTA", WsV2EventType::OrderbooksDelta),
      ("TRADES", WsV2EventType::Trades),
      ("FUNDING_RATES", WsV2EventType::FundingRates),
      ("PRICES.MARK", WsV2EventType::PricesMark),
      ("PRICES.INDEX", WsV2EventType::PricesIndex),
      ("CANDLES", WsV2EventType::Candles),
      ("ACCOUNT.POSITION", WsV2EventType::AccountPosition),
      ("ACCOUNT.ORDER", WsV2EventType::AccountOrder),
      ("ACCOUNT.TRADE", WsV2EventType::AccountTrade),
      ("ACCOUNT.BALANCE", WsV2EventType::AccountBalance),
      ("ACCOUNT.SPOT_BALANCE", WsV2EventType::AccountSpotBalance),
      ("ACCOUNT.DEPOSIT", WsV2EventType::AccountDeposit),
      ("ACCOUNT.WITHDRAWAL", WsV2EventType::AccountWithdrawal),
    ],
    "FUTURE.V2",
  );
}

#[test]
fn ids_decimals_errors_and_envelopes_complete_coverage() {
  // Int IDs conversions, Display, FromStr.
  let oid = OrderId::from(101_i64);
  assert_eq!(i64::from(oid), 101);
  assert_eq!(oid.to_string(), "101");

  let aid = AccountId::from(202_i64);
  assert_eq!(i64::from(aid), 202);
  assert_eq!(AccountId::from_str("202").unwrap(), aid);
  assert_eq!(aid.to_string(), "202");

  let cid = ClientId::from(303_u64);
  assert_eq!(u64::from(cid), 303);
  assert_eq!(ClientId::from_str("303").unwrap(), cid);
  assert_eq!(cid.to_string(), "303");

  let bid = BuilderId::from(404_u64);
  assert_eq!(u64::from(bid), 404);
  assert_eq!(BuilderId::from_str("404").unwrap(), bid);
  assert_eq!(bid.to_string(), "404");

  let asset_id = AssetId::from(505_u64);
  assert_eq!(u64::from(asset_id), 505);
  assert_eq!(AssetId::from_str("505").unwrap(), asset_id);
  assert_eq!(asset_id.to_string(), "505");

  let vid = VaultId::from(606_u32);
  assert_eq!(u32::from(vid), 606);
  assert_eq!(VaultId::from_str("606").unwrap(), vid);
  assert_eq!(vid.to_string(), "606");

  let tid = TradeId::from(707_i64);
  assert_eq!(i64::from(tid), 707);
  assert_eq!(TradeId::from_str("707").unwrap(), tid);
  assert_eq!(tid.to_string(), "707");

  let cur = Cursor::from(808_u64);
  assert_eq!(u64::from(cur), 808);
  assert_eq!(Cursor::from_str("808").unwrap(), cur);

  let nonce = Nonce::from(9_u32);
  assert_eq!(u32::from(nonce), 9);
  assert_eq!(Nonce::from_str("9").unwrap(), nonce);
  assert_eq!(nonce.to_string(), "9");

  let ts_ms = TimestampMs::from(1_700_000_000_000_i64);
  assert_eq!(i64::from(ts_ms), 1_700_000_000_000);
  assert_eq!(TimestampMs::from_str("1700000000000").unwrap(), ts_ms);
  assert_eq!(ts_ms.to_string(), "1700000000000");

  let ts_sec = TimestampSec::from(1_700_000_000_i64);
  assert_eq!(i64::from(ts_sec), 1_700_000_000);
  assert_eq!(TimestampSec::from_str("1700000000").unwrap(), ts_sec);
  assert_eq!(ts_sec.to_string(), "1700000000");
  assert!(TimestampSec::ZERO.is_zero());

  // String IDs Deref, AsRef, Borrow, Display, FromStr, into_inner, PartialEq both sides.
  let m = MarketName::from_str("BTC-USD").unwrap();
  assert_eq!(m.deref(), "BTC-USD");
  assert_eq!(m.as_ref(), "BTC-USD");
  assert_eq!(<MarketName as Borrow<str>>::borrow(&m), "BTC-USD");
  assert_eq!(m.to_string(), "BTC-USD");
  assert!(m == *"BTC-USD");
  assert!(m == "BTC-USD");
  assert!(*"BTC-USD" == m);
  assert!("BTC-USD" == m);
  assert_eq!(m.into_inner().as_str(), "BTC-USD");

  let a = AssetName::from_static("USD");
  assert_eq!(a.to_string(), "USD");
  assert_eq!(a.as_ref(), "USD");
  assert_eq!(AssetName::from_str("USD").unwrap(), a);
  assert_eq!(AssetName::from(String::from("USD")), a);
  assert_eq!(Utf8Bytes::from(a).as_str(), "USD");

  let ext = ExternalOrderId::from_static("ext-99");
  assert_eq!(ext.as_str(), "ext-99");
  assert_eq!(ext.to_string(), "ext-99");

  assert!(StarkFeltHex::is_valid_str("0X1a2B"));
  assert!(!StarkFeltHex::is_valid_str("no-prefix"));
  assert!(!StarkFeltHex::is_valid_str(
    "0x00000000000000000000000000000000000000000000000000000000000000001"
  ));
  assert!(EvmAddress::is_valid_str(
    "0X3600000000000000000000000000000000000000"
  ));
  assert!(!EvmAddress::is_valid_str(
    "0x360000000000000000000000000000000000000z"
  ));

  // Decimal conversions & arithmetic operators.
  assert_eq!(Decimal::try_from("12.34").unwrap().to_string(), "12.34");
  assert_eq!(
    Decimal::try_from(String::from("56.78"))
      .unwrap()
      .to_string(),
    "56.78"
  );
  assert_eq!(
    Decimal::from(1_u8) + Decimal::from(2_u16),
    Decimal::from(3_u32)
  );
  assert_eq!(
    Decimal::from(10_u64) - Decimal::from(4_i8),
    Decimal::from(6_i16)
  );
  assert_eq!(Decimal::from(-7_i32), -Decimal::from(7_i64));
  assert!(Decimal::from_scaled_i64(1, 29).is_none());

  // ErrorCode, Empty, ApiResponse, BuilderConfig, error types.
  let ec = ErrorCode::from(1141);
  assert_eq!(i32::from(ec), 1141);
  assert_eq!(ec.to_string(), "1141");
  assert!(serde_json::from_str::<Empty>("123").is_err());
  let opt_empty: Option<Empty> = serde_json::from_str("null").unwrap();
  assert_eq!(opt_empty, None);

  let ok_resp = ApiResponse::ok(42_u32);
  assert!(ok_resp.is_ok());
  assert_eq!(ok_resp.into_optional_data().unwrap(), Some(42));

  let ok_pag = ApiResponse::ok_paginated(7_u32, Pagination::new(Some(Cursor::new(3)), 1));
  let (st, data, err, pag) = ok_pag.into_parts();
  assert_eq!(st, ApiStatus::Ok);
  assert_eq!(data, Some(7));
  assert!(err.is_none());
  assert_eq!(pag.unwrap().count(), 1);

  let ok_missing: ApiResponse<u32> = serde_json::from_str(r#"{"status":"OK"}"#).unwrap();
  assert_eq!(ok_missing.clone().into_optional_data().unwrap(), None);
  assert_eq!(
    ok_missing.into_data().unwrap_err(),
    EnvelopeError::MissingData
  );

  let err_resp = ApiResponse::<u32>::err(ApiError::new(ErrorCode::INVALID_MARKET, "bad market"));
  assert!(err_resp.is_error());
  assert!(err_resp.clone().into_optional_data().unwrap_err().is_api());
  assert!(err_resp.into_data().unwrap_err().is_api());

  let err_missing_obj: ApiResponse<u32> = serde_json::from_str(r#"{"status":"ERROR"}"#).unwrap();
  assert_eq!(
    err_missing_obj.clone().into_data().unwrap_err(),
    EnvelopeError::UnexpectedErrorStatus
  );
  assert_eq!(
    err_missing_obj.into_optional_data().unwrap_err(),
    EnvelopeError::UnexpectedErrorStatus
  );

  assert_eq!(ParseEnumError::new("Side").expected(), "Side");
  assert!(!ParseEnumError::new("Side").to_string().is_empty());
  assert_eq!(InvalidNonceError::new(0).value(), 0);
  assert!(!InvalidNonceError::new(0).to_string().is_empty());
  let bfe = InvalidBuilderFeeError::new(Decimal::ONE, Decimal::ZERO);
  assert_eq!(bfe.fee(), Decimal::ONE);
  assert_eq!(bfe.max(), Decimal::ZERO);
  assert!(!bfe.to_string().is_empty());
  assert!(!InvalidEvmAddressError::new().to_string().is_empty());
  assert!(!InvalidStarkFeltError::new().to_string().is_empty());

  let unchecked = BuilderConfig::new_unchecked(BuilderId::new(1), Decimal::ZERO);
  assert_eq!(unchecked.builder_id(), BuilderId::new(1));
  assert!(
    BuilderConfig::try_new_with_cap(BuilderId::new(1), Decimal::ZERO, -Decimal::ONE).is_err()
  );
}

#[test]
fn ws_v1_paths_all_variants_and_account_events_roundtrip_and_errors() {
  assert_eq!(
    WsV1Stream::Orderbooks(WsV1OrderbooksStream::new()).path_and_query(),
    "/stream.extended.exchange/v1/orderbooks"
  );
  assert_eq!(
    WsV1Stream::Orderbooks(WsV1OrderbooksStream::new().with_rfq(true).with_depth(1))
      .path_and_query(),
    "/stream.extended.exchange/v1/orderbooks/rfq?depth=1"
  );
  assert_eq!(
    WsV1Stream::PublicTrades(None).path_and_query(),
    "/stream.extended.exchange/v1/publicTrades"
  );
  assert_eq!(
    WsV1Stream::PublicTrades(Some(MarketName::from("BTC-USD"))).path_and_query(),
    "/stream.extended.exchange/v1/publicTrades/BTC-USD"
  );
  assert_eq!(
    WsV1Stream::Funding(None).path_and_query(),
    "/stream.extended.exchange/v1/funding"
  );
  assert_eq!(
    WsV1Stream::Funding(Some(MarketName::from("BTC-USD"))).path_and_query(),
    "/stream.extended.exchange/v1/funding/BTC-USD"
  );
  assert_eq!(
    WsV1Stream::MarkPrices(None).path_and_query(),
    "/stream.extended.exchange/v1/prices/mark"
  );
  assert_eq!(
    WsV1Stream::MarkPrices(Some(MarketName::from("BTC-USD"))).path_and_query(),
    "/stream.extended.exchange/v1/prices/mark/BTC-USD"
  );
  assert_eq!(
    WsV1Stream::IndexPrices(None).path_and_query(),
    "/stream.extended.exchange/v1/prices/index"
  );
  assert_eq!(
    WsV1Stream::IndexPrices(Some(MarketName::from("BTC-USD"))).path_and_query(),
    "/stream.extended.exchange/v1/prices/index/BTC-USD"
  );
  let candle_stream = WsV1Stream::Candles(WsV1CandlesStream::new(
    MarketName::from("BTC-USD"),
    CandleType::Trades,
    CandleInterval::Pt5m,
  ));
  assert!(!candle_stream.requires_auth());
  assert!(WsV1Stream::Account.requires_auth());

  let env: WsV1Envelope<u32> = serde_json::from_str(r#"{"data":7,"ts":100,"seq":1}"#).unwrap();
  assert_eq!(env.into_data(), 7);

  // All 7 WsV1AccountMessage event variants in BOTH forward and reversed (`data` before `type`) order.
  let v1_payloads: &[(&str, &str)] = &[
    (
      "ORDER",
      r#"{"orders":[{"id":1,"accountId":42,"externalId":"e1","market":"BTC-USD","type":"LIMIT","side":"BUY","status":"NEW","price":"90000","qty":"0.1","reduceOnly":false,"postOnly":true,"createdTime":1,"updatedTime":2}]}"#,
    ),
    (
      "TRADE",
      r#"{"trades":[{"id":2,"accountId":42,"market":"BTC-USD","orderId":1,"side":"BUY","price":"90000","qty":"0.1","value":"9000","fee":"1","tradeType":"TRADE","createdTime":1,"isTaker":false}]}"#,
    ),
    (
      "BALANCE",
      r#"{"balance":{"collateralName":"USD","balance":"100","equity":"100","availableForTrade":"90","availableForWithdrawal":"80","unrealisedPnl":"0","initialMargin":"10","marginRatio":"0.1","updatedTime":1}}"#,
    ),
    (
      "POSITION",
      r#"{"positions":[{"id":3,"accountId":42,"market":"BTC-USD","side":"LONG","leverage":"10","size":"0.1","value":"9000","openPrice":"90000","markPrice":"90100","unrealisedPnl":"10","realisedPnl":"0","createdAt":1,"updatedAt":2}]}"#,
    ),
    (
      "SPOT_BALANCE",
      r#"{"spotBalances":[{"asset":"BTCSPOT","balance":"0.5","updatedAt":1700000000}]}"#,
    ),
    (
      "DEPOSIT",
      r#"{"id":"d1","accountId":42,"asset":"USD","amount":"100","status":"PROCESSED","timestamp":1}"#,
    ),
    (
      "WITHDRAWAL",
      r#"{"id":"w1","accountId":42,"asset":"USD","amount":"50","status":"COMPLETED","timestamp":1}"#,
    ),
  ];

  for &(tag, data) in v1_payloads {
    let fwd = format!(
      r#"{{"type":"{tag}","data":{data},"ts":1000,"seq":1,"sourceEventId":77,"isSnapshot":true}}"#
    );
    let rev = format!(
      r#"{{"data":{data},"isSnapshot":true,"sourceEventId":77,"seq":1,"ts":1000,"type":"{tag}"}}"#
    );
    let m1: WsV1AccountMessage = serde_json::from_str(&fwd).unwrap();
    let m2: WsV1AccountMessage = serde_json::from_str(&rev).unwrap();
    assert_eq!(m1, m2);
    assert_eq!(m1.event().wire_type(), tag);
    assert_eq!(m1.source_event_id(), Some(77));
    assert_eq!(m1.is_snapshot(), Some(true));
    let rt: WsV1AccountMessage =
      serde_json::from_str(&serde_json::to_string(&m1).unwrap()).unwrap();
    assert_eq!(rt, m1);
  }

  // Error branches on WsV1AccountMessage.
  for bad in [
    r#"[]"#,
    r#"{"type":"ORDER","type":"ORDER","data":{"orders":[]},"ts":1,"seq":1}"#,
    r#"{"type":"ORDER","data":{"orders":[]},"data":{"orders":[]},"ts":1,"seq":1}"#,
    r#"{"type":"ORDER","data":{"orders":[]},"ts":1,"ts":2,"seq":1}"#,
    r#"{"type":"ORDER","data":{"orders":[]},"ts":1,"seq":1,"seq":2}"#,
    r#"{"type":"ORDER","data":{"orders":[]},"ts":1,"seq":1,"sourceEventId":1,"sourceEventId":2}"#,
    r#"{"type":"ORDER","data":{"orders":[]},"ts":1,"seq":1,"isSnapshot":true,"isSnapshot":false}"#,
    r#"{"type":"UNKNOWN_EV","data":{},"ts":1,"seq":1}"#,
    r#"{"data":{},"type":"UNKNOWN_EV","ts":1,"seq":1}"#,
    r#"{"data":{"orders":[]},"ts":1,"seq":1}"#,
    r#"{"type":"ORDER","ts":1,"seq":1}"#,
    r#"{"type":"ORDER","data":{"orders":[]},"seq":1}"#,
    r#"{"type":"ORDER","data":{"orders":[]},"ts":1}"#,
  ] {
    assert!(
      serde_json::from_str::<WsV1AccountMessage>(bad).is_err(),
      "expected error for {bad}"
    );
  }
  let v1_unknown_field = r#"{"type":"ORDER","data":{"orders":[]},"ts":1,"seq":1,"extraField":123}"#;
  #[cfg(feature = "strict-serde")]
  assert!(serde_json::from_str::<WsV1AccountMessage>(v1_unknown_field).is_err());
  #[cfg(not(feature = "strict-serde"))]
  assert!(serde_json::from_str::<WsV1AccountMessage>(v1_unknown_field).is_ok());
}

#[test]
fn ws_v2_rpc_id_subscribe_request_response_and_account_exhaustive() {
  // WsV2RpcId conversions, Display, FromStr, serde edges.
  let id = WsV2RpcId::from(99_u64);
  assert_eq!(u64::from(id), 99);
  assert_eq!(id.to_string(), "99");
  assert_eq!(WsV2RpcId::from_str("99").unwrap(), id);
  assert!(WsV2RpcId::from_str("not-num").is_err());
  assert_eq!(
    serde_json::from_str::<WsV2RpcId>("\"42\"").unwrap().get(),
    42
  );
  assert_eq!(
    serde_json::from_value::<WsV2RpcId>(serde_json::json!(7))
      .unwrap()
      .get(),
    7
  );
  assert!(serde_json::from_str::<WsV2RpcId>("-1").is_err());
  assert!(serde_json::from_str::<WsV2RpcId>("\"abc\"").is_err());
  assert!(serde_json::from_str::<WsV2RpcId>("true").is_err());

  // All WsV2SubscribeParams scopes: topic_id, forward + reversed serde round-trip.
  let all_params = vec![
    (
      WsV2SubscribeParams::Orderbooks(WsV2OrderbooksSelector::new()),
      "orderbooks.all",
    ),
    (
      WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(WsV2BookDepth::Full),
      ),
      "orderbooks.BTC-USD",
    ),
    (
      WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(WsV2BookDepth::Top),
      ),
      "orderbooks.1.BTC-USD",
    ),
    (
      WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("NVDA-USD"))
          .with_rfq_only(true),
      ),
      "orderbooks.NVDA-USD.rfq",
    ),
    (
      WsV2SubscribeParams::Trades(
        WsV2MarketSelector::new().with_market(MarketName::from("BTC-USD")),
      ),
      "trades.BTC-USD",
    ),
    (
      WsV2SubscribeParams::FundingRates(WsV2MarketSelector::new()),
      "funding-rates.all",
    ),
    (
      WsV2SubscribeParams::Prices(WsV2PricesSelector::new(WsV2PriceType::Index)),
      "prices.index.all",
    ),
    (
      WsV2SubscribeParams::Candles(WsV2CandlesSelector::new(
        WsV2CandleType::Mark,
        MarketName::from("ETH-USD"),
        CandleInterval::Pt15m,
      )),
      "candles.mark.ETH-USD.PT15M",
    ),
    (
      WsV2SubscribeParams::Account(WsV2AccountSubscribeParams::new(
        WsV2AccountSelector::new(AccountId::new(7)),
        "k-secret",
      )),
      "account.7",
    ),
  ];

  for (params, expected_topic) in all_params {
    assert_eq!(params.topic_id(), expected_topic);
    let json = serde_json::to_string(&params).unwrap();
    let rt: WsV2SubscribeParams = serde_json::from_str(&json).unwrap();
    assert_eq!(rt, params);

    // Reverse key order so `selector` precedes `scope` -> exercises `decode_buffered_selector`.
    let val: serde_json::Value = serde_json::from_str(&json).unwrap();
    let obj = val.as_object().unwrap();
    let mut rev_parts = Vec::new();
    if let Some(ak) = obj.get("apiKey") {
      rev_parts.push(format!("\"apiKey\":{ak}"));
    }
    rev_parts.push(format!("\"selector\":{}", obj["selector"]));
    rev_parts.push(format!("\"scope\":{}", obj["scope"]));
    let rev_json = format!("{{{}}}", rev_parts.join(","));
    let rev_rt: WsV2SubscribeParams = serde_json::from_str(&rev_json).unwrap();
    assert_eq!(rev_rt, params);
  }

  // WsV2SubscribeParams error paths.
  for bad in [
    r#"[]"#,
    r#"{"scope":"trades","scope":"trades","selector":{}}"#,
    r#"{"scope":"trades","selector":{},"selector":{}}"#,
    r#"{"scope":"account","selector":{"account":1},"apiKey":"a","apiKey":"b"}"#,
    r#"{"scope":"unknown","selector":{}}"#,
    r#"{"selector":{},"scope":"unknown"}"#,
    r#"{"selector":{}}"#,
    r#"{"scope":"trades"}"#,
    r#"{"scope":"account","selector":{"account":1}}"#,
  ] {
    assert!(
      serde_json::from_str::<WsV2SubscribeParams>(bad).is_err(),
      "expected subscribe params error for {bad}"
    );
  }
  let sub_extra = r#"{"scope":"trades","selector":{},"extra":true}"#;
  #[cfg(feature = "strict-serde")]
  assert!(serde_json::from_str::<WsV2SubscribeParams>(sub_extra).is_err());
  #[cfg(not(feature = "strict-serde"))]
  assert!(serde_json::from_str::<WsV2SubscribeParams>(sub_extra).is_ok());

  // WsV2Request forward + reversed + error branches (without calling WsV2Request::unsubscribe).
  let list_rev: WsV2Request =
    serde_json::from_str(r#"{"params":{},"id":9,"method":"list-subscriptions","jsonrpc":"2.0"}"#)
      .unwrap();
  assert_eq!(list_rev.method(), WsV2Method::ListSubscriptions);
  let list_fwd: WsV2Request =
    serde_json::from_str(r#"{"jsonrpc":"2.0","id":10,"method":"list-subscriptions","params":{}}"#)
      .unwrap();
  assert_eq!(list_fwd.method(), WsV2Method::ListSubscriptions);
  let ping_fwd: WsV2Request =
    serde_json::from_str(r#"{"jsonrpc":"2.0","id":11,"method":"ping","params":{}}"#).unwrap();
  assert_eq!(ping_fwd.method(), WsV2Method::Ping);

  for bad in [
    r#"[]"#,
    r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#,
    r#"{"jsonrpc":"2.0","jsonrpc":"2.0","id":1,"method":"ping"}"#,
    r#"{"jsonrpc":"2.0","id":1,"id":2,"method":"ping"}"#,
    r#"{"jsonrpc":"2.0","id":1,"method":"ping","method":"ping"}"#,
    r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":{},"params":{}}"#,
    r#"{"id":1,"method":"ping"}"#,
    r#"{"jsonrpc":"2.0","method":"ping"}"#,
    r#"{"jsonrpc":"2.0","id":1}"#,
    r#"{"jsonrpc":"2.0","id":1,"method":"subscribe"}"#,
  ] {
    assert!(
      serde_json::from_str::<WsV2Request>(bad).is_err(),
      "expected WsV2Request error for {bad}"
    );
  }
  let req_extra = r#"{"jsonrpc":"2.0","id":1,"method":"ping","extra":1}"#;
  #[cfg(feature = "strict-serde")]
  assert!(serde_json::from_str::<WsV2Request>(req_extra).is_err());
  #[cfg(not(feature = "strict-serde"))]
  assert!(serde_json::from_str::<WsV2Request>(req_extra).is_ok());

  // WsV2Response is_ok / is_error branches.
  let err_resp: WsV2Response =
    serde_json::from_str(r#"{"jsonrpc":"2.0","id":"1","error":{"code":-32602,"message":"bad"}}"#)
      .unwrap();
  assert!(err_resp.is_error());
  assert!(!err_resp.is_ok());
  let status_err: WsV2Response = serde_json::from_str(
    r#"{"jsonrpc":"2.0","id":"1","result":{"method":"ping","status":"ERROR"}}"#,
  )
  .unwrap();
  assert!(status_err.is_error());

  // WsV2PushEnvelope::into_data.
  let push_env: WsV2PushEnvelope<u32> = serde_json::from_str(
    r#"{"type":"TRADES","data":5,"ts":100,"seq":0,"subscription":"trades.all"}"#,
  )
  .unwrap();
  assert_eq!(push_env.into_data(), Some(5));

  // All 7 WsV2AccountMessage variants in forward + reversed order (with optional error & sourceEventId).
  let v2_payloads: &[(&str, &str)] = &[
    (
      "ACCOUNT.POSITION",
      r#"{"positions":[{"id":3,"accountId":42,"market":"BTC-USD","side":"LONG","leverage":"10","size":"0.1","value":"9000","openPrice":"90000","markPrice":"90100","unrealisedPnl":"10","realisedPnl":"0","createdAt":1,"updatedAt":2}]}"#,
    ),
    (
      "ACCOUNT.ORDER",
      r#"{"orders":[{"id":1,"accountId":42,"externalId":"e1","market":"BTC-USD","type":"LIMIT","side":"BUY","status":"NEW","price":"90000","qty":"0.1","reduceOnly":false,"postOnly":true,"createdTime":1,"updatedTime":2}]}"#,
    ),
    (
      "ACCOUNT.TRADE",
      r#"{"trades":[{"id":2,"accountId":42,"market":"BTC-USD","orderId":1,"side":"BUY","price":"90000","qty":"0.1","value":"9000","fee":"1","tradeType":"TRADE","createdTime":1,"isTaker":false}]}"#,
    ),
    (
      "ACCOUNT.BALANCE",
      r#"{"balance":{"collateralName":"USD","balance":"100","equity":"100","availableForTrade":"90","availableForWithdrawal":"80","unrealisedPnl":"0","initialMargin":"10","marginRatio":"0.1","updatedTime":1}}"#,
    ),
    (
      "ACCOUNT.SPOT_BALANCE",
      r#"{"spotBalances":[{"asset":"BTCSPOT","balance":"0.5","updatedAt":1700000000}]}"#,
    ),
    (
      "ACCOUNT.DEPOSIT",
      r#"{"id":"d1","accountId":42,"asset":"USD","amount":"100","status":"PROCESSED","timestamp":1}"#,
    ),
    (
      "ACCOUNT.WITHDRAWAL",
      r#"{"id":"w1","accountId":42,"asset":"USD","amount":"50","status":"COMPLETED","timestamp":1}"#,
    ),
  ];

  for &(tag, data) in v2_payloads {
    let fwd = format!(
      r#"{{"type":"{tag}","data":{data},"isSnapshot":true,"ts":100,"seq":0,"subscription":"account.42","error":"warn","sourceEventId":55}}"#
    );
    let rev = format!(
      r#"{{"data":{data},"sourceEventId":55,"error":"warn","subscription":"account.42","seq":0,"ts":100,"isSnapshot":true,"type":"{tag}"}}"#
    );
    let m1: WsV2AccountMessage = serde_json::from_str(&fwd).unwrap();
    let m2: WsV2AccountMessage = serde_json::from_str(&rev).unwrap();
    assert_eq!(m1, m2);
    assert_eq!(m1.payload().wire_type(), tag);
    assert_eq!(m1.error(), Some("warn"));
    assert_eq!(m1.source_event_id(), Some(55));
    let rt: WsV2AccountMessage =
      serde_json::from_str(&serde_json::to_string(&m1).unwrap()).unwrap();
    assert_eq!(rt, m1);
  }

  for bad in [
    r#"[]"#,
    r#"{"type":"ACCOUNT.ORDER","type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"subscription":"account.1"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"subscription":"account.1"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"isSnapshot":true,"ts":1,"seq":0,"subscription":"account.1"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"ts":2,"seq":0,"subscription":"account.1"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"seq":1,"subscription":"account.1"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"subscription":"a","subscription":"b"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"subscription":"a","error":null,"error":null}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"subscription":"a","sourceEventId":1,"sourceEventId":2}"#,
    r#"{"type":"ACCOUNT.NOPE","data":{},"isSnapshot":false,"ts":1,"seq":0,"subscription":"a"}"#,
    r#"{"data":{},"type":"ACCOUNT.NOPE","isSnapshot":false,"ts":1,"seq":0,"subscription":"a"}"#,
    r#"{"data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"subscription":"a"}"#,
    r#"{"type":"ACCOUNT.ORDER","isSnapshot":false,"ts":1,"seq":0,"subscription":"a"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"ts":1,"seq":0,"subscription":"a"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"seq":0,"subscription":"a"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"subscription":"a"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0}"#,
  ] {
    assert!(
      serde_json::from_str::<WsV2AccountMessage>(bad).is_err(),
      "expected WsV2AccountMessage error for {bad}"
    );
  }
  let v2_extra = r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":false,"ts":1,"seq":0,"subscription":"a","extra":1}"#;
  #[cfg(feature = "strict-serde")]
  assert!(serde_json::from_str::<WsV2AccountMessage>(v2_extra).is_err());
  #[cfg(not(feature = "strict-serde"))]
  assert!(serde_json::from_str::<WsV2AccountMessage>(v2_extra).is_ok());
}

#[test]
fn serde_helper_edge_cases_and_buffered_value_types() {
  // u32_str_or_num and opt_u32_str_or_num on TradingConfig (str, num, null, negative, overflow, invalid).
  let tc_base = |max_num: &str, opt_per_mkt: &str| {
    format!(
      r#"{{
        "minOrderSize": "0.001",
        "minOrderSizeChange": "0.001",
        "minPriceChange": "0.1",
        "maxMarketOrderValue": "1000",
        "maxLimitOrderValue": "1000",
        "maxPositionValue": "1000",
        "maxLeverage": "10",
        "maxNumOrders": {max_num},
        "limitPriceCap": "0.05",
        "limitPriceFloor": "0.05",
        "riskFactorConfig": [],
        "maxNumOrdersPerMarket": {opt_per_mkt}
      }}"#
    )
  };
  let tc_str: TradingConfig = serde_json::from_str(&tc_base("\"200\"", "\"50\"")).unwrap();
  assert_eq!(tc_str.max_num_orders(), 200);
  assert_eq!(tc_str.max_num_orders_per_market(), Some(50));
  let tc_ser = serde_json::to_string(&tc_str).unwrap();
  assert!(tc_ser.contains("\"maxNumOrders\":\"200\""));
  assert!(tc_ser.contains("\"maxNumOrdersPerMarket\":\"50\""));

  let tc_num: TradingConfig = serde_json::from_str(&tc_base("100", "25")).unwrap();
  assert_eq!(tc_num.max_num_orders(), 100);
  assert_eq!(tc_num.max_num_orders_per_market(), Some(25));

  let tc_null: TradingConfig = serde_json::from_str(&tc_base("100", "null")).unwrap();
  assert_eq!(tc_null.max_num_orders_per_market(), None);
  let tc_null_ser = serde_json::to_string(&tc_null).unwrap();
  assert!(!tc_null_ser.contains("maxNumOrdersPerMarket"));

  for (a, b) in [
    ("-1", "null"),
    ("5000000000", "null"),
    ("\"notnum\"", "null"),
    ("true", "null"),
    ("10", "-1"),
    ("10", "5000000000"),
    ("10", "\"bad\""),
    ("10", "true"),
  ] {
    assert!(serde_json::from_str::<TradingConfig>(&tc_base(a, b)).is_err());
  }

  // vault_id_as_str (accepts int and str) & vault_id_as_int (accepts str and int).
  let ss_int: StarkSettlement = serde_json::from_str(
    r#"{"signature":{"r":"0x1","s":"0x2"},"starkKey":"0x3","collateralPosition":10001}"#,
  )
  .unwrap();
  assert_eq!(ss_int.collateral_position(), VaultId::new(10_001));
  assert!(
    serde_json::to_string(&ss_int)
      .unwrap()
      .contains("\"collateralPosition\":\"10001\"")
  );

  let ai_str: AccountInfo = serde_json::from_str(
    r#"{"accountId":42,"description":"M","accountIndex":0,"status":"ACTIVE","l2Key":"0x1","l2Vault":"10001"}"#,
  )
  .unwrap();
  assert_eq!(ai_str.l2_vault(), VaultId::new(10_001));
  assert!(
    serde_json::to_string(&ai_str)
      .unwrap()
      .contains("\"l2Vault\":10001")
  );

  // nonce_as_str accepts int; nonce_as_int accepts str.
  let order_int_nonce: NewOrderRequest = serde_json::from_str(
    r#"{
      "id":"e1","market":"BTC-USD","type":"LIMIT","side":"BUY","qty":"1","price":"100",
      "timeInForce":"GTT","expiryEpochMillis":1000,"fee":"0.001","nonce":55,
      "selfTradeProtectionLevel":"ACCOUNT"
    }"#,
  )
  .unwrap();
  assert_eq!(order_int_nonce.nonce(), Nonce::new(55));
  let tr_str_nonce: TransferRequest = serde_json::from_str(
    r#"{
      "fromVault":1,"fromAccount":2,"toVault":3,"toAccount":4,"amount":"10","transferredAsset":"USD",
      "settlement":{
        "amount":100,"assetId":"0x1","expirationTimestamp":1000,"nonce":"77",
        "receiverPositionId":"3","receiverPublicKey":"0x2","senderPositionId":"1","senderPublicKey":"0x3",
        "signature":{"r":"0x4","s":"0x5"}
      }
    }"#,
  )
  .unwrap();
  assert_eq!(tr_str_nonce.settlement().nonce(), Nonce::new(77));

  // BufferedValue / BufferedDeserializer negative int, null, bool, seq, map, enum, ignored_any.
  let buffered_mix = r#"{
    "data": {
      "positions": [{
        "id": -7,
        "accountId": 42,
        "market": "BTC-USD",
        "side": "LONG",
        "leverage": "10",
        "size": "0.1",
        "value": "9000",
        "openPrice": "90000",
        "markPrice": "90100",
        "liquidationPrice": null,
        "unrealisedPnl": "10",
        "realisedPnl": "0",
        "createdAt": 1,
        "updatedAt": 2
      }]
    },
    "ts": 100,
    "seq": 1,
    "type": "POSITION"
  }"#;
  let parsed: WsV1AccountMessage = serde_json::from_str(buffered_mix).unwrap();
  assert_eq!(parsed.event().unwrap_position_ref().positions()[0].id(), -7);

  // Also test AssetOperation deserialization.
  let op: AssetOperation = serde_json::from_str(
    r#"{"id":"op-1","type":"CLAIM","status":"COMPLETED","amount":"100","asset":"USD","time":1,"accountId":1}"#,
  )
  .unwrap();
  assert_eq!(op.operation_type(), &AssetOperationType::Claim);
  let _ = ThinVec::<u8>::empty();
}
