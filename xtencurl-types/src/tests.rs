use core::{mem::size_of, str::FromStr, time::Duration};
use std::string::ToString;

use crate::{
  ApiStatus, BuilderId, CandleInterval, CandleType, Cursor, Decimal, ErrorCode, Nonce,
  OpenInterestInterval, OrderId, OrderPriceType, OrderSortBy, OrderTpslType, Pagination,
  PositionSide, SelfTradeProtectionLevel, Side, ThinVec, TimeInForce, TimestampMs, TimestampSec,
  TriggerDirection, Utf8Bytes, VaultId, WsV2BookDepth, WsV2CandleType, WsV2Method, WsV2PriceType,
  ids::MAX_SAFE_NONCE,
  rest::builder::{BuilderConfig, MAX_DEFAULT_BUILDER_FEE},
};

#[test]
fn decimal_exact_precision_and_arithmetic() {
  // Live mainnet extremes: 24 significant digits and scale 17.
  let wide = Decimal::from_str_exact("17443152.5926000000000000").unwrap();
  assert_eq!(wide.to_string(), "17443152.5926000000000000");
  assert_eq!(wide.normalize().to_string(), "17443152.5926");
  assert_eq!(wide.scale(), 16);

  let deep_scale = Decimal::from_str("11.20483532531999904").unwrap();
  assert_eq!(deep_scale.scale(), 17);
  assert_eq!(deep_scale.to_string(), "11.20483532531999904");
  assert!(deep_scale.is_positive());
  assert!(!deep_scale.is_negative());
  assert!(!deep_scale.is_zero());

  let neg = -Decimal::ONE;
  assert!(neg.is_negative());
  assert_eq!(neg.abs(), Decimal::ONE);
  assert!(Decimal::ZERO.is_zero());
  assert!(!Decimal::ZERO.is_negative());
  assert!(!Decimal::ZERO.is_positive());

  let fee = Decimal::from_scaled_u64(12, 4).unwrap();
  assert_eq!(fee, MAX_DEFAULT_BUILDER_FEE);
  assert_eq!(fee.to_string(), "0.0012");
  assert_eq!(
    Decimal::from_scaled_i64(-250, 2).unwrap().to_string(),
    "-2.50"
  );
  assert!(Decimal::from_scaled_u64(1, 29).is_none());

  let sum = Decimal::from(2_u32).checked_add(Decimal::from(3_u32));
  assert_eq!(sum, Some(Decimal::from(5_u32)));
  assert_eq!(
    Decimal::TEN.checked_sub(Decimal::ONE),
    Some(Decimal::from(9_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_mul(Decimal::TEN),
    Some(Decimal::from(100_u32))
  );
  assert_eq!(Decimal::TEN.checked_div(Decimal::ZERO), None);
  assert!(Decimal::from_str_exact("not-a-number").is_err());
}

#[test]
fn ids_nonces_and_timestamps() {
  assert_eq!(OrderId::new(42).get(), 42);
  assert_eq!(OrderId::from_str("42").unwrap(), OrderId::new(42));
  assert_eq!(
    Cursor::new(1_784_963_886_257_016_831).to_string(),
    "1784963886257016831"
  );
  assert_eq!(VaultId::new(10_001).get(), 10_001);

  assert!(Nonce::try_new(0).is_err());
  assert_eq!(Nonce::try_new(1).unwrap().get(), 1);
  assert_eq!(
    Nonce::try_new(MAX_SAFE_NONCE).unwrap().get(),
    MAX_SAFE_NONCE
  );
  assert!(Nonce::try_new(MAX_SAFE_NONCE + 1).is_err());

  let ms = TimestampMs::new(1_797_008_400_000);
  assert!(!ms.is_zero());
  assert_eq!(ms.as_millis(), 1_797_008_400_000);
  assert_eq!(ms.as_secs_trunc(), TimestampSec::new(1_797_008_400));
  assert!(TimestampMs::ZERO.is_zero());

  let sec = TimestampSec::new(1_701_563_440);
  assert!(!sec.is_zero());
  assert_eq!(sec.to_millis(), Some(TimestampMs::new(1_701_563_440_000)));
  assert_eq!(TimestampSec::new(i64::MAX).to_millis(), None);
}

#[test]
fn closed_enums_round_trip() {
  assert_eq!(Side::Buy.opposite(), Side::Sell);
  assert_eq!(Side::Sell.opposite(), Side::Buy);
  assert_eq!(PositionSide::Long.opposite(), PositionSide::Short);
  assert_eq!(PositionSide::Short.opposite(), PositionSide::Long);

  assert_eq!(ApiStatus::from_str("OK").unwrap(), ApiStatus::Ok);
  assert_eq!(ApiStatus::from_str("ERROR").unwrap(), ApiStatus::Error);
  assert!(ApiStatus::from_str("PENDING").is_err());

  assert_eq!(TimeInForce::from_str("GTT").unwrap(), TimeInForce::Gtt);
  assert_eq!(TimeInForce::from_str("IOC").unwrap(), TimeInForce::Ioc);
  assert_eq!(TimeInForce::from_str("TOB").unwrap(), TimeInForce::Tob);
  assert_eq!(TimeInForce::from_str("FOK").unwrap(), TimeInForce::Fok);

  assert_eq!(
    SelfTradeProtectionLevel::from_str("CLIENT").unwrap(),
    SelfTradeProtectionLevel::Client
  );
  assert_eq!(
    OrderTpslType::from_str("POSITION").unwrap(),
    OrderTpslType::Position
  );
  assert_eq!(
    TriggerDirection::from_str("UP").unwrap(),
    TriggerDirection::Up
  );
  assert_eq!(
    OrderPriceType::from_str("LIMIT").unwrap(),
    OrderPriceType::Limit
  );
  assert_eq!(
    OrderSortBy::from_str("UPDATED_AT").unwrap(),
    OrderSortBy::UpdatedAt
  );
  assert_eq!(
    CandleType::from_str("mark-prices").unwrap(),
    CandleType::MarkPrices
  );
  assert_eq!(
    CandleType::from_str("index-prices").unwrap(),
    CandleType::IndexPrices
  );

  // Quirk #8: only PT1H and P1D are valid; P1H must be rejected.
  assert_eq!(
    OpenInterestInterval::from_str("PT1H").unwrap(),
    OpenInterestInterval::Pt1h
  );
  assert_eq!(
    OpenInterestInterval::Pt1h.as_duration(),
    Duration::from_secs(3600)
  );
  assert_eq!(
    OpenInterestInterval::from_str("P1D").unwrap(),
    OpenInterestInterval::P1d
  );
  assert!(OpenInterestInterval::from_str("P1H").is_err());

  let intervals = [
    ("PT1M", CandleInterval::Pt1m, 60),
    ("PT5M", CandleInterval::Pt5m, 300),
    ("PT15M", CandleInterval::Pt15m, 900),
    ("PT30M", CandleInterval::Pt30m, 1800),
    ("PT1H", CandleInterval::Pt1h, 3600),
    ("PT2H", CandleInterval::Pt2h, 7200),
    ("PT4H", CandleInterval::Pt4h, 14_400),
    ("PT8H", CandleInterval::Pt8h, 28_800),
    ("PT12H", CandleInterval::Pt12h, 43_200),
    ("P1D", CandleInterval::P1d, 86_400),
    ("P7D", CandleInterval::P7d, 7 * 86_400),
    ("P30D", CandleInterval::P30d, 30 * 86_400),
  ];
  for (wire, variant, secs) in intervals {
    assert_eq!(CandleInterval::from_str(wire).unwrap(), variant);
    assert_eq!(variant.as_str(), wire);
    assert_eq!(variant.as_duration(), Duration::from_secs(secs));
  }

  assert_eq!(WsV2BookDepth::from_str("1").unwrap(), WsV2BookDepth::Top);
  assert_eq!(
    WsV2PriceType::from_str("index").unwrap(),
    WsV2PriceType::Index
  );
  assert_eq!(
    WsV2CandleType::from_str("last").unwrap(),
    WsV2CandleType::Last
  );
  assert_eq!(
    WsV2Method::from_str("list-subscriptions").unwrap(),
    WsV2Method::ListSubscriptions
  );
}

#[test]
fn error_codes_builder_config_and_thin_vec_layout() {
  assert!(ErrorCode::RATE_LIMITED.is_rate_limit());
  assert!(ErrorCode::RFQ_RATE_LIMITED.is_rate_limit());
  assert!(ErrorCode::SYSTEM_OVERLOADED.is_rate_limit());
  assert!(!ErrorCode::ACTION_NOT_ALLOWED.is_rate_limit());
  assert!(ErrorCode::INVALID_STARKEX_SIGNATURE.is_auth_error());
  assert!(ErrorCode::UNAUTHORIZED.is_auth_error());
  assert_eq!(
    ErrorCode::INVALID_LEVERAGE_MAX_POSITION_VALUE_EXCEEDED.get(),
    10501
  );
  assert_eq!(ErrorCode::MIGRATION_IN_PROGRESS.get(), 50008);

  let cfg =
    BuilderConfig::try_new(BuilderId::new(7), Decimal::from_str("0.0005").unwrap()).unwrap();
  assert_eq!(cfg.builder_id(), BuilderId::new(7));
  assert_eq!(cfg.builder_fee().to_string(), "0.0005");
  assert_eq!(
    cfg.effective_fee_rate(Decimal::from_str("0.00025").unwrap()),
    Some(Decimal::from_str("0.00075").unwrap())
  );
  assert!(BuilderConfig::try_new(BuilderId::new(7), Decimal::from_str("0.0013").unwrap()).is_err());
  assert!(
    BuilderConfig::try_new(BuilderId::new(7), Decimal::from_str("-0.0001").unwrap()).is_err()
  );
  assert!(
    BuilderConfig::try_new_with_cap(
      BuilderId::new(7),
      Decimal::from_str("0.0004").unwrap(),
      Decimal::from_str("0.0003").unwrap(),
    )
    .is_err()
  );

  assert_eq!(size_of::<ThinVec<u64>>(), size_of::<usize>());
  assert_eq!(size_of::<Option<ThinVec<u64>>>(), size_of::<usize>());
  let empty: ThinVec<u64> = ThinVec::empty();
  assert!(empty.is_empty());
  assert_eq!(empty.len(), 0);
  assert_eq!(empty.strong_count(), 0);

  let empty_text = Utf8Bytes::new();
  assert!(empty_text.is_empty());
  let static_text = Utf8Bytes::from_static("BTC-USD");
  assert_eq!(static_text.as_str(), "BTC-USD");
  assert_eq!(Utf8Bytes::copy_from_str("OK").as_str(), "OK");
  assert_eq!(Utf8Bytes::try_copy_from_str("BUY").unwrap().as_str(), "BUY");
  assert_eq!(
    Decimal::try_from(Utf8Bytes::from_static("123.45")).unwrap(),
    Decimal::from_str("123.45").unwrap()
  );
  assert_eq!(
    Side::try_from(Utf8Bytes::from_static("BUY")).unwrap(),
    Side::Buy
  );

  let page = Pagination::new(Some(Cursor::new(99)), 2);
  assert_eq!(page.cursor(), Some(Cursor::new(99)));
  assert_eq!(page.count(), 2);
}

#[cfg(feature = "serde")]
mod serde_core_tests {
  use super::*;
  use crate::Empty;

  #[test]
  fn decimal_rejects_json_numbers_and_preserves_trailing_zeros() {
    let val: Decimal = serde_json::from_str(r#""17443152.5926000000000000""#).unwrap();
    assert_eq!(
      serde_json::to_string(&val).unwrap(),
      r#""17443152.5926000000000000""#
    );
    assert!(serde_json::from_str::<Decimal>("123.45").is_err());
  }

  #[test]
  fn empty_accepts_null_and_empty_object_and_enforces_strict_serde() {
    assert_eq!(serde_json::from_str::<Empty>("null").unwrap(), Empty);
    assert_eq!(serde_json::from_str::<Empty>("{}").unwrap(), Empty);
    assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");

    let extra = serde_json::from_str::<Empty>(r#"{"unexpected":1}"#);
    #[cfg(feature = "strict-serde")]
    assert!(extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(extra.unwrap(), Empty);
  }

  #[test]
  fn open_interest_interval_serde_rejects_p1h() {
    assert_eq!(
      serde_json::from_str::<OpenInterestInterval>(r#""PT1H""#).unwrap(),
      OpenInterestInterval::Pt1h
    );
    assert!(serde_json::from_str::<OpenInterestInterval>(r#""P1H""#).is_err());
  }

  #[test]
  fn utf8_bytes_serde_round_trip() {
    let text: Utf8Bytes = serde_json::from_str(r#""BTC-USD""#).unwrap();
    assert_eq!(text.as_str(), "BTC-USD");
    assert_eq!(serde_json::to_string(&text).unwrap(), r#""BTC-USD""#);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use std::{format, string::String};

  use super::*;
  use crate::{
    AccountId, ApiError, EvmAddress, MarketName, MarketStatus, MarketType, OrderStatusReason,
    ReferenceMarket, StarkFeltHex,
    rest::account::UpdateAccountInfoRequest,
    ws::{
      v1::{WsV1CandlesStream, WsV1OrderbooksStream, WsV1Stream},
      v2::{
        WsV2AccountSelector, WsV2AccountSubscribeParams, WsV2CandlesSelector, WsV2MarketSelector,
        WsV2OrderbooksSelector, WsV2PricesSelector, WsV2SubscribeParams,
      },
    },
  };

  #[test]
  fn thin_vec_utf8_bytes_views_and_address_validation() {
    let v = ThinVec::from_slice(&[1_u32, 2, 3]);
    let v2 = v.clone();
    assert!(ThinVec::ptr_eq(&v, &v2));
    assert_eq!(v.strong_count(), 2);
    assert_eq!(v.as_slice(), &[1, 2, 3]);
    let mut v3 = v2;
    let taken = v3.take();
    assert!(v3.is_empty());
    assert_eq!(taken.as_slice(), &[1, 2, 3]);

    let from_static = MarketName::from_static("BTC-USD");
    let from_utf8 = MarketName::new(Utf8Bytes::from_static("BTC-USD"));
    assert_eq!(from_static, from_utf8);
    assert_eq!(Utf8Bytes::from(from_static).as_str(), "BTC-USD");
    let owned_market = String::from("ETH-USD");
    assert_eq!(MarketName::from(owned_market.as_str()).as_str(), "ETH-USD");
    assert_eq!(MarketName::from(owned_market).as_str(), "ETH-USD");

    let api_err = ApiError::new(ErrorCode::BAD_REQUEST, "invalid request");
    let msg: &str = api_err.message();
    assert_eq!(msg, "invalid request");
    assert_eq!(api_err.debug_info(), None);

    let upd = UpdateAccountInfoRequest::new().with_description(Utf8Bytes::from_static("primary"));
    let desc: Option<&str> = upd.description();
    assert_eq!(desc, Some("primary"));

    let arc_usdc_str = String::from("0x3600000000000000000000000000000000000000");
    let arc_usdc = EvmAddress::try_new(arc_usdc_str.as_str()).unwrap();
    assert!(arc_usdc.is_valid());
    assert_eq!(EvmAddress::try_new(arc_usdc_str).unwrap(), arc_usdc);
    assert_eq!(
      EvmAddress::try_new(Utf8Bytes::from_static(
        "0x3600000000000000000000000000000000000000"
      ))
      .unwrap(),
      arc_usdc
    );
    assert!(EvmAddress::try_new("0x1234").is_err());
    assert!(EvmAddress::try_new("3600000000000000000000000000000000000000").is_err());

    let felt_str =
      String::from("0x019ec96d4aea6fdc6f0b5f393fec3f186aefa8f0b8356f43d07b921ff48aa5da");
    let felt = StarkFeltHex::try_new(felt_str.as_str()).unwrap();
    assert!(felt.is_valid());
    assert_eq!(StarkFeltHex::try_new(felt_str).unwrap(), felt);
    assert!(StarkFeltHex::try_new("0x").is_err());
    assert!(StarkFeltHex::try_new("0xzzzz").is_err());
  }

  #[test]
  fn open_enums_and_reference_market_literal_null() {
    assert_eq!(ReferenceMarket::from("null"), ReferenceMarket::None);
    assert!(ReferenceMarket::None.is_none());
    assert_eq!(ReferenceMarket::None.as_str(), "null");
    assert_eq!(
      ReferenceMarket::from("us_equity"),
      ReferenceMarket::UsEquity
    );
    assert_eq!(
      ReferenceMarket::from("future_cal").unwrap_other().as_str(),
      "future_cal"
    );

    assert!(MarketType::from("SPOT").is_spot());
    assert!(MarketType::from("PERPETUAL").is_perpetual());
    assert_eq!(
      MarketType::from(Utf8Bytes::from_static("PERPETUAL")),
      MarketType::Perpetual
    );
    assert_eq!(
      MarketType::from(Utf8Bytes::from_static("OPTION"))
        .unwrap_other()
        .as_str(),
      "OPTION"
    );
    let dyn_other = String::from("FUTURE_CONTRACT");
    assert_eq!(
      MarketType::from(dyn_other.as_str()).as_str(),
      "FUTURE_CONTRACT"
    );
    assert_eq!(MarketType::from(dyn_other).as_str(), "FUTURE_CONTRACT");
    assert!(MarketStatus::from("REDUCE_ONLY_OI").is_reduce_only_oi());
    assert!(OrderStatusReason::from("TPSL_OTHER_SIDE_FILLED").is_tpsl_other_side_filled());
    assert!(OrderStatusReason::from("TRADING_OFF_MODE").is_trading_off_mode());
  }

  #[test]
  fn ws_v1_paths_and_ws_v2_topics_and_secret_redaction() {
    let rfq_book = WsV1Stream::Orderbooks(
      WsV1OrderbooksStream::new()
        .with_market(MarketName::from("NVDA-USD"))
        .with_rfq(true),
    );
    assert!(!rfq_book.requires_auth());
    assert_eq!(
      rfq_book.path_and_query(),
      "/stream.extended.exchange/v1/orderbooks/rfq/NVDA-USD"
    );

    let bbo = WsV1Stream::Orderbooks(
      WsV1OrderbooksStream::new()
        .with_market(MarketName::from("BTC-USD"))
        .with_depth(1),
    );
    assert_eq!(
      bbo.path_and_query(),
      "/stream.extended.exchange/v1/orderbooks/BTC-USD?depth=1"
    );

    let candles = WsV1Stream::Candles(WsV1CandlesStream::new(
      MarketName::from("BTC-USD"),
      CandleType::MarkPrices,
      CandleInterval::Pt1m,
    ));
    assert_eq!(
      candles.path_and_query(),
      "/stream.extended.exchange/v1/candles/BTC-USD/mark-prices?interval=PT1M"
    );
    assert!(WsV1Stream::Account.requires_auth());
    assert_eq!(
      WsV1Stream::Account.path_and_query(),
      "/stream.extended.exchange/v1/account"
    );

    let top_sel = WsV2OrderbooksSelector::new()
      .with_market(MarketName::from("BTC-USD"))
      .with_depth(WsV2BookDepth::Top);
    assert!(top_sel.is_valid());
    assert_eq!(
      WsV2SubscribeParams::Orderbooks(top_sel.clone()).topic_id(),
      "orderbooks.1.BTC-USD"
    );
    assert!(!top_sel.with_rfq_only(true).is_valid());

    let rfq_sel = WsV2OrderbooksSelector::new()
      .with_market(MarketName::from("AAPL-USD"))
      .with_rfq_only(true);
    assert!(rfq_sel.is_valid());
    assert_eq!(
      WsV2SubscribeParams::Orderbooks(rfq_sel).topic_id(),
      "orderbooks.AAPL-USD.rfq"
    );
    assert_eq!(
      WsV2SubscribeParams::Trades(WsV2MarketSelector::new()).topic_id(),
      "trades.all"
    );
    assert_eq!(
      WsV2SubscribeParams::FundingRates(
        WsV2MarketSelector::new().with_market(MarketName::from("BTC-USD"))
      )
      .topic_id(),
      "funding-rates.BTC-USD"
    );
    assert_eq!(
      WsV2SubscribeParams::Prices(
        WsV2PricesSelector::new(WsV2PriceType::Mark).with_market(MarketName::from("ETH-USD"))
      )
      .topic_id(),
      "prices.mark.ETH-USD"
    );
    assert_eq!(
      WsV2SubscribeParams::Candles(WsV2CandlesSelector::new(
        WsV2CandleType::Last,
        MarketName::from("BTC-USD"),
        CandleInterval::Pt1m,
      ))
      .topic_id(),
      "candles.last.BTC-USD.PT1M"
    );

    let acct = WsV2AccountSubscribeParams::new(
      WsV2AccountSelector::new(AccountId::new(42)),
      "super-secret-api-key",
    );
    let debug_text = format!("{acct:?}");
    assert!(!debug_text.contains("super-secret-api-key"));
    assert!(debug_text.contains("[REDACTED]"));
    assert_eq!(WsV2SubscribeParams::Account(acct).topic_id(), "account.42");
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod wire_serde_tests {
  use super::*;
  use crate::{
    AccountId, ApiResponse, AssetName, DepositStatus, EvmAddress, ExternalOrderId, MarketName,
    MarketStatus, MarketType, OrderStatus, OrderStatusReason, OrderType, ReferenceMarket,
    StarkFeltHex, TradeId, TradeType, TradingHours, WithdrawalStatus,
    rest::{
      account::{
        AccountInfo, AssetOperation, Balance, FundingPayment, HistoricalPosition, LeverageSetting,
        Position, RebatesStats, SpotBalance, TradingFee,
      },
      builder::{BuilderDashboard, BuilderTrade},
      info::{
        Asset, Candle, ExchangeSettings, FundingRatePoint, InterestRateCurvesResponse,
        InterestRateSnapshot, LatestInterestRateCurveResponse, Market, MarketStats, MarketStatsRow,
        OpenInterestPoint, OrderBookSnapshot, PublicTrade, StarknetConfig, SystemStatus,
        VaultPerformance, VaultPerformancePoint, VaultSummary,
      },
      order::{
        AccountTrade, ConditionalTrigger, CreateOrderRfq, LimitOrderSettlement, MassCancelRequest,
        NewOrderRequest, Order, PlacedOrder, StarkSettlement, StarkSignature, TpslTrigger,
      },
      transfer::{
        BridgeConfig, BridgeQuote, StarkTransferSettlement, StarkWithdrawalExpiration,
        StarkWithdrawalSettlement, TransferRequest, TransferResponse, WithdrawalRequest,
        WithdrawalResponse,
      },
    },
    ws::{
      v1::{WsOrderBookData, WsPriceData, WsV1AccountMessage, WsV1Envelope},
      v2::{
        WsV2AccountMessage, WsV2AccountSelector, WsV2AccountSubscribeParams,
        WsV2OrderbooksSelector, WsV2PushEnvelope, WsV2Request, WsV2Response, WsV2RpcId,
        WsV2SubscribeParams,
      },
    },
  };

  #[test]
  fn rest_envelope_ok_paginated_and_error() {
    let ok_json = r#"{
      "status": "OK",
      "data": "1.0234",
      "pagination": { "cursor": 1784963886257016831, "count": 2 }
    }"#;
    let env: ApiResponse<Decimal> = serde_json::from_str(ok_json).unwrap();
    assert!(env.is_ok());
    assert_eq!(
      env.pagination().unwrap().cursor(),
      Some(Cursor::new(1_784_963_886_257_016_831))
    );
    assert_eq!(env.into_data().unwrap().to_string(), "1.0234");

    let err_json = r#"{
      "status": "ERROR",
      "error": { "code": 1141, "message": "Duplicate external order id" }
    }"#;
    let err_env: ApiResponse<PlacedOrder> = serde_json::from_str(err_json).unwrap();
    assert!(err_env.is_error());
    let err = err_env.into_data().unwrap_err().unwrap_api();
    assert_eq!(err.code(), ErrorCode::DUPLICATE_EXTERNAL_ORDER_ID);
    assert_eq!(err.message(), "Duplicate external order id");
  }

  #[test]
  fn market_quirks_reference_null_ms_funding_tradable_from_and_adl() {
    let json = r#"{
      "status": "OK",
      "data": [
        {
          "name": "BTC-USD",
          "uiName": "BTC-USD",
          "category": "Crypto",
          "assetName": "BTC",
          "assetPrecision": 5,
          "collateralAssetName": "USD",
          "collateralAssetPrecision": 6,
          "active": true,
          "status": "ACTIVE",
          "type": "PERPETUAL",
          "marketStats": {
            "dailyVolume": "17443152.5926000000000000",
            "dailyVolumeBase": "190.12345",
            "dailyPriceChange": "412.50",
            "dailyPriceChangePercentage": "0.0045",
            "dailyLow": "91000.0",
            "dailyHigh": "93500.0",
            "lastPrice": "92412.5",
            "askPrice": "92413.0",
            "bidPrice": "92412.0",
            "markPrice": "92412.25",
            "indexPrice": "92411.80",
            "fundingRate": "0.0000125",
            "nextFundingRate": 1797008400000,
            "openInterest": "55000000.00",
            "openInterestBase": "595.15",
            "deleverageLevels": {
              "shortPositions": [{ "level": 1, "rankingLowerBound": "0.2" }],
              "longPositions": [{ "level": 5, "rankingLowerBound": "0.95" }]
            }
          },
          "tradingConfig": {
            "minOrderSize": "0.001",
            "minOrderSizeChange": "0.0001",
            "minPriceChange": "0.1",
            "maxMarketOrderValue": "1000000",
            "maxLimitOrderValue": "5000000",
            "maxPositionValue": "20000000",
            "maxLeverage": "50",
            "maxNumOrders": "200",
            "limitPriceCap": "0.05",
            "limitPriceFloor": "0.05",
            "riskFactorConfig": [
              { "upperBound": "1000000", "riskFactor": "0.02", "isAvailableForUsers": true }
            ]
          },
          "l2Config": {
            "type": "STARKX",
            "collateralId": "0x1",
            "collateralResolution": 1000000,
            "syntheticId": "0x4254432d36",
            "syntheticResolution": 1000000
          },
          "visibleOnUi": true,
          "createdAt": 1700000000000,
          "isRfq": false,
          "tradingHours": "CONTINUOUS",
          "isOffHours": false,
          "referenceMarket": "null"
        },
        {
          "name": "XTENSPOT-USD",
          "assetName": "XTENSPOT",
          "assetPrecision": 2,
          "collateralAssetName": "USD",
          "collateralAssetPrecision": 6,
          "active": true,
          "status": "PRELISTED",
          "type": "SPOT",
          "marketStats": {
            "dailyVolume": "0",
            "dailyVolumeBase": "0",
            "dailyPriceChange": "0",
            "dailyPriceChangePercentage": "0",
            "dailyLow": "0",
            "dailyHigh": "0",
            "lastPrice": "0",
            "askPrice": "0",
            "bidPrice": "0",
            "markPrice": "0",
            "indexPrice": "0",
            "fundingRate": "0",
            "nextFundingRate": 0,
            "openInterest": "0",
            "openInterestBase": "0",
            "deleverageLevels": { "shortPositions": [], "longPositions": [] }
          },
          "tradingConfig": {
            "minOrderSize": "1",
            "minOrderSizeChange": "0.01",
            "minPriceChange": "0.0001",
            "maxMarketOrderValue": "100000",
            "maxLimitOrderValue": "500000",
            "maxPositionValue": "1000000",
            "maxLeverage": "1",
            "maxNumOrders": 100,
            "limitPriceCap": "0.1",
            "limitPriceFloor": "0.1",
            "riskFactorConfig": []
          },
          "l2Config": {
            "type": "STARKX",
            "collateralId": "0x1",
            "collateralResolution": 1000000,
            "syntheticId": "0x5854454e",
            "syntheticResolution": 1000000
          },
          "tradableFrom": 1797200000000,
          "isRfq": true,
          "tradingHours": "REGULAR",
          "isOffHours": true,
          "referenceMarket": "us_equity"
        }
      ]
    }"#;

    let resp: ApiResponse<ThinVec<Market>> = serde_json::from_str(json).unwrap();
    let markets = resp.into_data().unwrap();
    assert_eq!(markets.len(), 2);

    let btc = &markets[0];
    assert!(btc.is_perpetual());
    assert!(!btc.is_rfq());
    assert_eq!(btc.reference_market(), Some(&ReferenceMarket::None));
    assert_eq!(btc.trading_hours(), Some(&TradingHours::Continuous));
    assert_eq!(btc.trading_config().max_num_orders(), 200);
    assert_eq!(
      btc.trading_config().risk_factor_config()[0].is_available_for_users(),
      Some(true)
    );
    assert_eq!(
      btc.market_stats().next_funding_rate(),
      TimestampMs::new(1_797_008_400_000)
    );
    assert_eq!(
      btc
        .market_stats()
        .deleverage_levels()
        .short_positions()
        .len(),
      1
    );
    assert_eq!(
      btc
        .market_stats()
        .deleverage_levels()
        .long_positions()
        .len(),
      1
    );

    // Round-trip preserves literal `"null"` string on `referenceMarket`.
    let reencoded = serde_json::to_string(btc).unwrap();
    assert!(reencoded.contains(r#""referenceMarket":"null""#));

    let spot = &markets[1];
    assert!(spot.is_spot());
    assert!(spot.is_rfq());
    assert_eq!(spot.status(), &MarketStatus::Prelisted);
    assert_eq!(
      spot.tradable_from(),
      Some(TimestampMs::new(1_797_200_000_000))
    );
    assert!(spot.market_stats().next_funding_rate().is_zero());
    assert_eq!(spot.reference_market(), Some(&ReferenceMarket::UsEquity));

    // Quirk #7: GET /info/markets/NONEXISTENT/stats returns HTTP 200 with all-zero MarketStats.
    let unknown_stats_json = r#"{
      "dailyVolume": "0",
      "dailyVolumeBase": "0",
      "dailyPriceChange": "0",
      "dailyPriceChangePercentage": "0",
      "dailyLow": "0",
      "dailyHigh": "0",
      "lastPrice": "0",
      "askPrice": "0",
      "bidPrice": "0",
      "markPrice": "0",
      "indexPrice": "0",
      "fundingRate": "0",
      "nextFundingRate": 0,
      "openInterest": "0",
      "openInterestBase": "0",
      "deleverageLevels": { "shortPositions": [], "longPositions": [] }
    }"#;
    let unknown_stats: MarketStats = serde_json::from_str(unknown_stats_json).unwrap();
    assert!(unknown_stats.daily_volume().is_zero());
    assert!(unknown_stats.last_price().is_zero());
    assert!(unknown_stats.next_funding_rate().is_zero());
    assert!(
      unknown_stats
        .deleverage_levels()
        .short_positions()
        .is_empty()
    );
    assert!(
      unknown_stats
        .deleverage_levels()
        .long_positions()
        .is_empty()
    );
  }

  #[test]
  fn asset_arc_address_candles_without_v_and_public_market_data() {
    let assets_json = r#"[
      {
        "id": 1,
        "name": "USD",
        "precision": 6,
        "active": true,
        "isCollateral": true,
        "settlementExternalId": "0x1",
        "settlementResolution": 1000000,
        "l1Id": "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
        "l1Resolution": 1000000,
        "arcAddress": "0x3600000000000000000000000000000000000000"
      },
      {
        "id": 42,
        "name": "BTC",
        "precision": 5,
        "active": true,
        "isCollateral": false,
        "settlementExternalId": "0x4254432d36",
        "settlementResolution": 1000000,
        "l1Id": ""
      }
    ]"#;
    let assets: ThinVec<Asset> = serde_json::from_str(assets_json).unwrap();
    assert_eq!(
      assets[0].arc_address(),
      Some(&EvmAddress::from(
        "0x3600000000000000000000000000000000000000"
      ))
    );
    assert_eq!(assets[1].l1_id(), "");
    assert_eq!(assets[1].arc_address(), None);

    // Quirk #6: trades candle has `v`, mark-prices candle omits `v`.
    let trade_candle: Candle = serde_json::from_str(
      r#"{"o":"92000.0","l":"91900.0","h":"92500.0","c":"92400.0","v":"12.345","T":1797008400000}"#,
    )
    .unwrap();
    assert_eq!(trade_candle.volume().unwrap().to_string(), "12.345");

    let mark_candle: Candle = serde_json::from_str(
      r#"{"o":"92000.0","l":"91900.0","h":"92500.0","c":"92400.0","T":1797008400000}"#,
    )
    .unwrap();
    assert_eq!(mark_candle.volume(), None);
    let mark_encoded = serde_json::to_string(&mark_candle).unwrap();
    assert!(!mark_encoded.contains(r#""v""#));

    let ob: OrderBookSnapshot = serde_json::from_str(
      r#"{"market":"BTC-USD","bid":[{"qty":"1.5","price":"92400.0"}],"ask":[{"qty":"2.0","price":"92401.0"}]}"#,
    )
    .unwrap();
    assert_eq!(ob.best_bid().unwrap().price().to_string(), "92400.0");
    assert_eq!(ob.best_ask().unwrap().qty().to_string(), "2.0");

    let pub_trade: PublicTrade = serde_json::from_str(
      r#"{"i":9001,"m":"BTC-USD","S":"BUY","tT":"TRADE","T":1797008400123,"p":"92400.5","q":"0.25"}"#,
    )
    .unwrap();
    assert_eq!(pub_trade.id(), TradeId::new(9001));
    assert_eq!(pub_trade.trade_type(), &TradeType::Trade);

    let funding: FundingRatePoint =
      serde_json::from_str(r#"{"m":"BTC-USD","f":"0.0000125","T":1797008400000}"#).unwrap();
    assert_eq!(funding.funding_rate().to_string(), "0.0000125");

    let oi: OpenInterestPoint =
      serde_json::from_str(r#"{"i":"55000000.00","I":"595.15","t":1797008400000}"#).unwrap();
    assert_eq!(oi.open_interest_usd().to_string(), "55000000.00");
    assert_eq!(oi.open_interest_base().to_string(), "595.15");

    let vault: VaultSummary = serde_json::from_str(
      r#"{
        "equity": "12345678.90",
        "walletBalance": "12000000.00",
        "last30dApr": "0.185",
        "lastMonthApr": "0.172",
        "exposure": "4500000.00",
        "numberOfDepositors": 1420,
        "ageDays": 180,
        "profitShare": "0.10",
        "aprBreakdown": { "tradingApr": "0.12", "fundingApr": "0.065" }
      }"#,
    )
    .unwrap();
    assert_eq!(vault.last_30d_apr().to_string(), "0.185");
    assert_eq!(vault.number_of_depositors(), 1420);

    let _perf: VaultPerformancePoint =
      serde_json::from_str(r#"{"timestamp":1797008400000,"equity":"12345678.90","apr":"0.18"}"#)
        .unwrap();
    let _curve: InterestRateSnapshot = serde_json::from_str(
      r#"{"asset":"USD","timestamp":1797008400000,"points":[{"utilization":"0.5","borrowRate":"0.08","supplyRate":"0.04"}]}"#,
    )
    .unwrap();
    let _status: SystemStatus = serde_json::from_str(r#"{"status":"OPERATIONAL"}"#).unwrap();
    let live_status: SystemStatus =
      serde_json::from_str(r#"{"operationalStatus":"FULLY_OPERATIONAL"}"#).unwrap();
    assert_eq!(live_status.status(), "FULLY_OPERATIONAL");
    let _settings: ExchangeSettings =
      serde_json::from_str(r#"{"maxBuilderFeeRate":"0.0012"}"#).unwrap();
    let live_settings: ExchangeSettings = serde_json::from_str(
      r#"{"starknetContractAddress":"0x062da0780fae50d68cecaa5a051606dc21217ba290969b302db4dd99d2e9b470"}"#,
    )
    .unwrap();
    assert!(live_settings.starknet_contract_address().is_some());
    let _sn: StarknetConfig = serde_json::from_str(
      r#"{"name":"Perpetuals","version":"v0","chainId":"SN_MAIN","revision":1}"#,
    )
    .unwrap();
    let live_perf: VaultPerformance = serde_json::from_str(
      r#"{
        "totalPnl": "35860.612439",
        "aprPercentage": "0.0890",
        "maxDrawdown": "0.0003",
        "profitFactor": "67.1859",
        "winRate": "0.9585",
        "tradingVolume": "6297018.53342",
        "sharpeRatio": "1.22",
        "aprBreakdown": { "baseApr": "0.0352", "maxExtraApr": "0.0538" }
      }"#,
    )
    .unwrap();
    assert_eq!(
      live_perf.apr_breakdown().unwrap().base_apr().unwrap(),
      Decimal::from_str("0.0352").unwrap()
    );
    let live_latest_empty: LatestInterestRateCurveResponse = serde_json::from_str("{}").unwrap();
    assert!(live_latest_empty.item().is_none());
    let live_curves: InterestRateCurvesResponse = serde_json::from_str(
      r#"{
        "items": [{
          "timestamp": 1797667200000,
          "amountBorrowed": "121919.368023",
          "globalCurve": {
            "currentUtilization": "0.003553",
            "currentRate": "0.014955",
            "targetUtilization": "0.10",
            "minRate": "0.0144",
            "targetRate": "0.03",
            "maxRate": "3.600001"
          },
          "assetCurves": [{
            "assetId": 94,
            "curve": {
              "currentUtilization": "0.117706",
              "currentRate": "0",
              "targetUtilization": "1",
              "minRate": "0",
              "targetRate": "0",
              "maxRate": "0"
            },
            "calculatedRate": "0",
            "amountBorrowed": "4038810.20351"
          }]
        }]
      }"#,
    )
    .unwrap();
    assert_eq!(live_curves.items().len(), 1);
    assert_eq!(live_curves.items()[0].asset_curves().len(), 1);
    let live_stats_row: MarketStatsRow = serde_json::from_str(
      r#"{
        "market": "BTC-USD",
        "stats": {
          "dailyVolume": "100",
          "dailyVolumeBase": "1",
          "dailyPriceChange": "0",
          "dailyPriceChangePercentage": "0",
          "dailyLow": "100",
          "dailyHigh": "100",
          "lastPrice": "100",
          "askPrice": "101",
          "bidPrice": "99",
          "markPrice": "100",
          "indexPrice": "100",
          "fundingRate": "0",
          "nextFundingRate": 0,
          "openInterest": "100",
          "openInterestBase": "1",
          "deleverageLevels": { "shortPositions": [], "longPositions": [] }
        }
      }"#,
    )
    .unwrap();
    assert_eq!(live_stats_row.market().as_str(), "BTC-USD");
  }

  #[test]
  fn builder_dashboard_trades_and_order_request_codecs() {
    let dash: BuilderDashboard = serde_json::from_str(
      r#"{
        "total": [{ "builderName": "TideSift", "volume": "50000000.00", "extendedFees": "12500.00", "activeUsers": 320 }],
        "day": [{ "builderName": "TideSift", "volume": "2500000.00", "extendedFees": "625.00", "activeUsers": 85 }],
        "week": [{ "builderName": "TideSift", "volume": "15000000.00", "extendedFees": "3750.00", "activeUsers": 190 }],
        "month": [{ "builderName": "TideSift", "volume": "40000000.00", "extendedFees": "10000.00", "activeUsers": 290 }],
        "daily": [{ "date": "2026-12-12", "builderName": "TideSift", "volume": "2500000.00", "extendedFees": "625.00", "activeUsers": 85 }]
      }"#,
    )
    .unwrap();
    assert_eq!(dash.total()[0].builder_name(), "TideSift");
    assert_eq!(dash.day().len(), 1);
    assert_eq!(dash.week().len(), 1);
    assert_eq!(dash.month().len(), 1);
    assert_eq!(dash.daily()[0].date(), "2026-12-12");

    let minimal_dash: BuilderDashboard = serde_json::from_str(
      r#"{
        "total": [],
        "daily": []
      }"#,
    )
    .unwrap();
    assert!(minimal_dash.day().is_empty());
    assert!(minimal_dash.week().is_empty());
    assert!(minimal_dash.month().is_empty());

    // Counterparty (maker) fields are explicitly null when builder was taker.
    let trade: BuilderTrade = serde_json::from_str(
      r#"{
        "id": 777,
        "market": "BTC-USD",
        "price": "92400.0",
        "qty": "0.5",
        "value": "46200.0",
        "time": 1797008400000,
        "makerAccountId": null,
        "makerOrderId": null,
        "makerSide": null,
        "makerFee": null,
        "makerBuilderFee": null,
        "makerBuilderId": null,
        "takerAccountId": 1001,
        "takerOrderId": 555001,
        "takerSide": "BUY",
        "takerFee": "0.00025",
        "takerBuilderFee": "0.0001",
        "takerBuilderId": 99
      }"#,
    )
    .unwrap();
    assert_eq!(trade.maker_account_id(), None);
    assert_eq!(trade.taker_builder_id(), Some(BuilderId::new(99)));
    assert_eq!(trade.taker_builder_fee().unwrap().to_string(), "0.0001");

    let builder_cfg =
      BuilderConfig::try_new(BuilderId::new(99), Decimal::from_str("0.0001").unwrap()).unwrap();
    let settlement = StarkSettlement::new(
      StarkSignature::new(StarkFeltHex::from("0x1a"), StarkFeltHex::from("0x2b")),
      StarkFeltHex::from("0x3c"),
      VaultId::new(10_001),
    );
    let req = NewOrderRequest::new(
      ExternalOrderId::from("ext-order-1"),
      MarketName::from("NVDA-USD"),
      OrderType::Limit,
      Side::Buy,
      Decimal::from_str("10").unwrap(),
      Decimal::from_str("140.50").unwrap(),
      TimeInForce::Gtt,
      TimestampMs::new(1_797_100_000_000),
      Decimal::from_str("0.00025").unwrap(),
      Nonce::try_new(123_456).unwrap(),
      SelfTradeProtectionLevel::Account,
    )
    .with_settlement(settlement.clone())
    .with_builder_config(builder_cfg)
    .with_rfq(
      CreateOrderRfq::new()
        .with_start_price(Decimal::from_str("140.10").unwrap())
        .with_max_reprice_steps(3),
    )
    .with_trigger(ConditionalTrigger::new(
      Decimal::from_str("139.00").unwrap(),
      crate::TriggerPriceType::Mark,
      TriggerDirection::Down,
      OrderPriceType::Limit,
    ))
    .with_take_profit(TpslTrigger::new(
      Decimal::from_str("150.00").unwrap(),
      crate::TriggerPriceType::Mark,
      Decimal::from_str("149.90").unwrap(),
      OrderPriceType::Limit,
      settlement,
    ));

    let encoded = serde_json::to_string(&req).unwrap();
    assert!(encoded.contains(r#""nonce":"123456""#));
    assert!(encoded.contains(r#""collateralPosition":"10001""#));
    assert!(encoded.contains(r#""builderId":99"#));
    assert!(encoded.contains(r#""builderFee":"0.0001""#));
    let decoded: NewOrderRequest = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, req);

    // Order alias quirk #13: accepts both `expiryTime` and `expireTime`.
    let order_with_expire_alias: Order = serde_json::from_str(
      r#"{
        "id": 123456789,
        "accountId": 42,
        "externalId": "ext-1",
        "market": "BTC-USD",
        "type": "LIMIT",
        "side": "BUY",
        "status": "NEW",
        "statusReason": "NONE",
        "price": "92000.0",
        "qty": "0.1",
        "reduceOnly": false,
        "postOnly": true,
        "payedFee": "0",
        "timeInForce": "TOB",
        "builderId": 99,
        "builderFee": "0.0001",
        "createdTime": 1797008400000,
        "updatedTime": 1797008400100,
        "expireTime": 1797094800000
      }"#,
    )
    .unwrap();
    assert_eq!(
      order_with_expire_alias.expiry_time(),
      Some(TimestampMs::new(1_797_094_800_000))
    );
    assert_eq!(order_with_expire_alias.status(), &OrderStatus::New);
    assert_eq!(
      order_with_expire_alias.status_reason(),
      Some(&OrderStatusReason::None)
    );

    let empty_mc = MassCancelRequest::new();
    assert!(empty_mc.is_empty_filter());
    let market_mc = empty_mc.with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]));
    assert!(!market_mc.is_empty_filter());

    let _limit_settlement = LimitOrderSettlement::new(
      StarkSignature::new(StarkFeltHex::from("0x1"), StarkFeltHex::from("0x2")),
      StarkFeltHex::from("0x3"),
      VaultId::new(10),
      VaultId::new(10),
      TimestampSec::new(1_798_000_000),
      Nonce::try_new(9).unwrap(),
    );
    let _acct_trade: AccountTrade = serde_json::from_str(
      r#"{
        "id": 500,
        "accountId": 42,
        "market": "BTCSPOT-USD",
        "orderId": 123456789,
        "side": "BUY",
        "price": "92000.0",
        "qty": "0.05",
        "value": "4600.0",
        "fee": "1.15",
        "tradeType": "TRADE",
        "createdTime": 1797008400200,
        "isTaker": true
      }"#,
    )
    .unwrap();
  }

  #[test]
  fn account_spot_balance_unix_seconds_and_transfers() {
    let info: AccountInfo = serde_json::from_str(
      r#"{
        "accountId": 42,
        "description": "Main",
        "accountIndex": 0,
        "status": "ACTIVE",
        "l2Key": "0xabc",
        "l2Vault": 10001
      }"#,
    )
    .unwrap();
    assert_eq!(info.l2_vault(), VaultId::new(10_001));

    let bal: Balance = serde_json::from_str(
      r#"{
        "collateralName": "USD",
        "balance": "10000.00",
        "equity": "10250.00",
        "availableForTrade": "8000.00",
        "availableForWithdrawal": "7500.00",
        "unrealisedPnl": "250.00",
        "initialMargin": "2250.00",
        "marginRatio": "0.2195",
        "spotEquity": "500.00",
        "spotEquityForAvailableForTrade": "450.00",
        "collateralReservedForSpotOrders": "100.00",
        "updatedTime": 1797008400000
      }"#,
    )
    .unwrap();
    assert_eq!(bal.updated_time(), TimestampMs::new(1_797_008_400_000));

    // §4.2 quirk: SpotBalance.updatedAt is Unix SECONDS.
    let spot_bal: SpotBalance = serde_json::from_str(
      r#"{
        "asset": "BTCSPOT",
        "balance": "0.25",
        "indexPrice": "92000.0",
        "notionalValue": "23000.0",
        "contributionFactor": "0.9",
        "equityContribution": "20700.0",
        "availableToWithdraw": "0.25",
        "updatedAt": 1701563440
      }"#,
    )
    .unwrap();
    assert_eq!(spot_bal.updated_at(), TimestampSec::new(1_701_563_440));

    let _pos: Position = serde_json::from_str(
      r#"{
        "id": 1,
        "accountId": 42,
        "market": "BTC-USD",
        "side": "LONG",
        "leverage": "10",
        "size": "0.5",
        "value": "46000.0",
        "openPrice": "91000.0",
        "markPrice": "92000.0",
        "unrealisedPnl": "500.0",
        "realisedPnl": "-12.5",
        "createdAt": 1797000000000,
        "updatedAt": 1797008400000
      }"#,
    )
    .unwrap();
    let _hist: HistoricalPosition = serde_json::from_str(
      r#"{
        "id": 2,
        "accountId": 42,
        "market": "ETH-USD",
        "side": "SHORT",
        "leverage": "5",
        "size": "1.0",
        "openPrice": "3400.0",
        "exitPrice": "3300.0",
        "realisedPnl": "98.0",
        "realisedPnlBreakdown": { "tradePnl": "100.0", "fundingFees": "-0.5", "openFees": "-0.75", "closeFees": "-0.75" },
        "createdTime": 1796000000000,
        "closedTime": 1796500000000
      }"#,
    )
    .unwrap();
    let _fp: FundingPayment = serde_json::from_str(
      r#"{
        "id": 3,
        "accountId": 42,
        "market": "BTC-USD",
        "positionId": 1,
        "side": "LONG",
        "size": "0.5",
        "markPrice": "92000.0",
        "fundingRate": "0.0000125",
        "fundingFee": "-0.575",
        "paidTime": 1797008400000
      }"#,
    )
    .unwrap();
    let fee: TradingFee = serde_json::from_str(
      r#"{"market":"BTC-USD","makerFeeRate":"0.0000","takerFeeRate":"0.00025","builderFeeRate":"0.0012"}"#,
    )
    .unwrap();
    assert_eq!(fee.builder_fee_rate(), Some(MAX_DEFAULT_BUILDER_FEE));
    let lev = LeverageSetting::new(MarketName::from("BTCSPOT-USD"), Decimal::ONE);
    assert_eq!(
      serde_json::to_string(&lev).unwrap(),
      r#"{"market":"BTCSPOT-USD","leverage":"1"}"#
    );
    let _op: AssetOperation = serde_json::from_str(
      r#"{"id":"op-1","type":"DEPOSIT","status":"PROCESSED","amount":"1000.0","asset":"USD","time":1797008400000,"accountId":42}"#,
    )
    .unwrap();
    let _reb: RebatesStats = serde_json::from_str(r#"{"totalPaid":"42.50"}"#).unwrap();

    let transfer = TransferRequest::new(
      VaultId::new(10_001),
      AccountId::new(42),
      VaultId::new(10_002),
      AccountId::new(43),
      Decimal::from_str("250.00").unwrap(),
      AssetName::from("USD"),
      StarkTransferSettlement::new(
        250_000_000,
        StarkFeltHex::from("0x1"),
        TimestampSec::new(1_798_800_000),
        Nonce::try_new(11).unwrap(),
        VaultId::new(10_002),
        StarkFeltHex::from("0x22"),
        VaultId::new(10_001),
        StarkFeltHex::from("0x11"),
        StarkSignature::new(StarkFeltHex::from("0xaa"), StarkFeltHex::from("0xbb")),
      ),
    );
    let transfer_rt: TransferRequest =
      serde_json::from_str(&serde_json::to_string(&transfer).unwrap()).unwrap();
    assert_eq!(transfer_rt, transfer);
    let _tr_resp: TransferResponse =
      serde_json::from_str(r#"{"validSignature":true,"id":88}"#).unwrap();

    let withdrawal = WithdrawalRequest::new(
      AccountId::new(42),
      Decimal::from_str("100.00").unwrap(),
      StarkWithdrawalSettlement::new(
        StarkFeltHex::from("0x019ec96d4aea6fdc6f0b5f393fec3f186aefa8f0b8356f43d07b921ff48aa5da"),
        VaultId::new(10_001),
        StarkFeltHex::from("0x1"),
        100_000_000,
        StarkWithdrawalExpiration::new(TimestampSec::new(1_798_300_000)),
        Nonce::try_new(123).unwrap(),
        StarkSignature::new(StarkFeltHex::from("0xcc"), StarkFeltHex::from("0xdd")),
      ),
    );
    let wd_json = serde_json::to_string(&withdrawal).unwrap();
    assert!(wd_json.contains(r#""expiration":{"seconds":1798300000}"#));
    let _wd_resp: WithdrawalResponse = serde_json::from_str(r#"{"id":99}"#).unwrap();
    let _bridge_cfg: BridgeConfig = serde_json::from_str(
      r#"{"chains":[{"chain":"ARC","contractAddress":"0x3600000000000000000000000000000000000000"}]}"#,
    )
    .unwrap();
    let _quote: BridgeQuote =
      serde_json::from_str(r#"{"id":"q-1","fee":"0.50","expiresAt":1797009000000}"#).unwrap();
  }

  #[test]
  fn ws_v1_quirks_bbo_depth_omitted_type_and_account_events() {
    // Quirk #10: depth=1 includes "d": "1" and omits "c" on levels.
    let bbo_json = r#"{
      "type": "SNAPSHOT",
      "data": {
        "t": "SNAPSHOT",
        "m": "BTC-USD",
        "b": [{ "q": "1.2", "p": "92400.0" }],
        "a": [{ "q": "0.8", "p": "92401.0" }],
        "d": "1"
      },
      "ts": 1797008400100,
      "seq": 1
    }"#;
    let bbo: WsV1Envelope<WsOrderBookData> = serde_json::from_str(bbo_json).unwrap();
    assert_eq!(bbo.seq(), 1);
    assert_eq!(bbo.data().depth(), Some("1"));
    assert_eq!(bbo.data().bids()[0].cumulative_qty(), None);

    // Quirk #11: publicTrades omits top-level "type".
    let trades_json = r#"{
      "data": [{ "i": 1, "m": "BTC-USD", "S": "SELL", "tT": "TRADE", "T": 1797008400200, "p": "92400.0", "q": "0.1" }],
      "ts": 1797008400205,
      "seq": 2
    }"#;
    let trades: WsV1Envelope<ThinVec<PublicTrade>> = serde_json::from_str(trades_json).unwrap();
    assert_eq!(trades.event_type(), None);
    assert_eq!(trades.data().len(), 1);

    let mark_json = r#"{
      "type": "MP",
      "data": { "m": "BTC-USD", "p": "92400.5", "ts": 1797008400300 },
      "ts": 1797008400301,
      "seq": 3,
      "sourceEventId": 999111
    }"#;
    let mark: WsV1Envelope<WsPriceData> = serde_json::from_str(mark_json).unwrap();
    assert_eq!(mark.source_event_id(), Some(999_111));
    assert_eq!(mark.data().price().to_string(), "92400.5");

    let dep_json = r#"{
      "type": "DEPOSIT",
      "data": {
        "id": "dep-1",
        "accountId": 42,
        "asset": "USD",
        "amount": "500.0",
        "status": "PROCESSED",
        "timestamp": 1797008400500
      },
      "ts": 1797008400501,
      "seq": 4
    }"#;
    let dep: WsV1AccountMessage = serde_json::from_str(dep_json).unwrap();
    assert!(dep.event().is_deposit());
    assert_eq!(
      dep.event().unwrap_deposit_ref().status(),
      &DepositStatus::Processed
    );
    let dep_rt: WsV1AccountMessage =
      serde_json::from_str(&serde_json::to_string(&dep).unwrap()).unwrap();
    assert_eq!(dep_rt, dep);
  }

  #[test]
  fn ws_v2_rpc_string_id_quirk_seq_zero_and_account_pushes() {
    // Quirk #12: live mainnet RPC ACK echoes "id": "1" as string even when client sent numeric 1.
    let live_ack = r#"{"id":"1","result":{"method":"subscribe","status":"OK","subscription":"orderbooks.1.BTC-USD"},"jsonrpc":"2.0"}"#;
    let ack: WsV2Response = serde_json::from_str(live_ack).unwrap();
    assert!(ack.is_ok());
    assert_eq!(ack.id(), WsV2RpcId::new(1));
    assert_eq!(
      ack.result().unwrap().subscription(),
      Some("orderbooks.1.BTC-USD")
    );

    let numeric_id: WsV2RpcId = serde_json::from_str("42").unwrap();
    assert_eq!(numeric_id, WsV2RpcId::new(42));
    assert_eq!(serde_json::to_string(&numeric_id).unwrap(), "42");

    let sub_req = WsV2Request::subscribe(
      WsV2RpcId::new(1),
      WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(WsV2BookDepth::Top),
      ),
    );
    let sub_json = serde_json::to_string(&sub_req).unwrap();
    assert!(sub_json.contains(r#""jsonrpc":"2.0""#));
    assert!(sub_json.contains(r#""id":1"#));
    let sub_rt: WsV2Request = serde_json::from_str(&sub_json).unwrap();
    assert_eq!(sub_rt, sub_req);

    let acct_sub = WsV2Request::subscribe(
      WsV2RpcId::new(2),
      WsV2SubscribeParams::Account(WsV2AccountSubscribeParams::new(
        WsV2AccountSelector::new(AccountId::new(42)),
        "secret-key",
      )),
    );
    let acct_sub_rt: WsV2Request =
      serde_json::from_str(&serde_json::to_string(&acct_sub).unwrap()).unwrap();
    assert_eq!(acct_sub_rt, acct_sub);

    let ping_rt: WsV2Request =
      serde_json::from_str(&serde_json::to_string(&WsV2Request::ping(WsV2RpcId::new(3))).unwrap())
        .unwrap();
    assert_eq!(ping_rt.method(), WsV2Method::Ping);

    let unsub_req = WsV2Request::unsubscribe(
      WsV2RpcId::new(4),
      WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(WsV2BookDepth::Top),
      ),
    );
    let unsub_rt: WsV2Request =
      serde_json::from_str(&serde_json::to_string(&unsub_req).unwrap()).unwrap();
    assert_eq!(unsub_rt, unsub_req);
    assert_eq!(unsub_rt.method(), WsV2Method::Unsubscribe);

    // JSON-RPC parse error omits `id`.
    let parse_err: WsV2Response =
      serde_json::from_str(r#"{"error":{"code":-32700,"message":"Parse error"},"jsonrpc":"2.0"}"#)
        .unwrap();
    assert!(parse_err.is_error());
    assert_eq!(parse_err.id(), WsV2RpcId::new(0));

    // WS v2 ACCOUNT.* nested `isSnapshot` and wrapped `deposit` / `withdrawal` payloads.
    let nested_dep: WsV2AccountMessage = serde_json::from_str(
      r#"{
        "type": "ACCOUNT.DEPOSIT",
        "data": {
          "isSnapshot": true,
          "deposit": {
            "assetId": 1,
            "amount": "100.0",
            "timestamp": 1797008400700,
            "status": "PROCESSED"
          }
        },
        "error": null,
        "ts": 1797008400701,
        "seq": 2,
        "subscription": "account.42"
      }"#,
    )
    .unwrap();
    assert!(nested_dep.is_snapshot());
    assert_eq!(
      nested_dep.payload().unwrap_deposit_ref().asset_id(),
      Some(crate::AssetId::new(1))
    );

    let list_req = WsV2Request::list_subscriptions(WsV2RpcId::new(5));
    let list_rt: WsV2Request =
      serde_json::from_str(&serde_json::to_string(&list_req).unwrap()).unwrap();
    assert_eq!(list_rt, list_req);
    assert_eq!(list_rt.method(), WsV2Method::ListSubscriptions);

    // WS v2 connection-level seq starts at 0.
    let push_json = r#"{
      "type": "ORDERBOOKS.SNAPSHOT",
      "data": { "m": "BTC-USD", "b": [{ "q": "1.0", "p": "92400.0" }], "a": [] },
      "error": null,
      "ts": 1797008400600,
      "seq": 0,
      "subscription": "orderbooks.1.BTC-USD"
    }"#;
    let push: WsV2PushEnvelope<WsOrderBookData> = serde_json::from_str(push_json).unwrap();
    assert_eq!(push.seq(), 0);
    assert_eq!(push.error(), None);
    assert_eq!(push.subscription(), "orderbooks.1.BTC-USD");

    let wd_push_json = r#"{
      "type": "ACCOUNT.WITHDRAWAL",
      "data": {
        "id": "wd-1",
        "accountId": 42,
        "asset": "USD",
        "amount": "250.0",
        "fee": "0.5",
        "status": "READY_FOR_CLAIM",
        "timestamp": 1797008400700
      },
      "isSnapshot": false,
      "error": null,
      "ts": 1797008400701,
      "seq": 1,
      "subscription": "account.42"
    }"#;
    let wd_push: WsV2AccountMessage = serde_json::from_str(wd_push_json).unwrap();
    assert!(!wd_push.is_snapshot());
    assert_eq!(
      wd_push.payload().unwrap_withdrawal_ref().status(),
      &WithdrawalStatus::ReadyForClaim
    );
    let wd_rt: WsV2AccountMessage =
      serde_json::from_str(&serde_json::to_string(&wd_push).unwrap()).unwrap();
    assert_eq!(wd_rt, wd_push);
  }

  #[test]
  fn strict_serde_policy_for_unknown_fields_and_open_enums() {
    let candle_extra =
      serde_json::from_str::<Candle>(r#"{"o":"1","l":"1","h":"1","c":"1","T":1,"extra":true}"#);
    #[cfg(feature = "strict-serde")]
    assert!(candle_extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(candle_extra.is_ok());

    let unknown_market_type = serde_json::from_str::<MarketType>(r#""OPTION""#);
    #[cfg(feature = "strict-serde")]
    assert!(unknown_market_type.is_err());
    #[cfg(not(feature = "strict-serde"))]
    {
      let parsed = unknown_market_type.unwrap();
      assert!(parsed.is_other());
      assert_eq!(parsed.as_str(), "OPTION");
      assert_eq!(serde_json::to_string(&parsed).unwrap(), r#""OPTION""#);
    }

    let unknown_ref = serde_json::from_str::<ReferenceMarket>(r#""eu_equity""#);
    #[cfg(feature = "strict-serde")]
    assert!(unknown_ref.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(unknown_ref.unwrap().as_str(), "eu_equity");

    let extra_public_api_key = serde_json::from_str::<WsV2SubscribeParams>(
      r#"{"scope":"trades","selector":{"market":"BTC-USD"},"apiKey":"should-not-be-here"}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(extra_public_api_key.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(extra_public_api_key.unwrap().is_trades());
  }

  #[test]
  fn ws_out_of_order_json_keys_and_from_value() {
    // 1. WsV1AccountMessage with `data` before `type` and via serde_json::Value (alphabetical keys).
    let v1_reversed = r#"{
      "data": {
        "id": "dep-rev",
        "accountId": 42,
        "asset": "USD",
        "amount": "125.5",
        "status": "PROCESSED",
        "timestamp": 1797008400500
      },
      "seq": 9,
      "ts": 1797008400501,
      "type": "DEPOSIT"
    }"#;
    let v1_msg: WsV1AccountMessage = serde_json::from_str(v1_reversed).unwrap();
    assert!(v1_msg.event().is_deposit());
    assert_eq!(
      v1_msg.event().unwrap_deposit_ref().status(),
      &DepositStatus::Processed
    );
    let v1_val: serde_json::Value = serde_json::from_str(v1_reversed).unwrap();
    let v1_from_val: WsV1AccountMessage = serde_json::from_value(v1_val).unwrap();
    assert_eq!(v1_from_val, v1_msg);

    // Duplicate `data` in reversed order must still be rejected.
    let v1_dup_data = r#"{
      "data": {"id":"1","accountId":42,"asset":"USD","amount":"1","status":"PROCESSED","timestamp":1},
      "type": "DEPOSIT",
      "data": {"id":"2","accountId":42,"asset":"USD","amount":"1","status":"PROCESSED","timestamp":1},
      "ts": 1,
      "seq": 1
    }"#;
    assert!(serde_json::from_str::<WsV1AccountMessage>(v1_dup_data).is_err());

    // 2. WsV2SubscribeParams with `selector` before `scope` and `apiKey` before both.
    let sub_reversed = r#"{
      "apiKey": "secret-key",
      "selector": { "account": 42 },
      "scope": "account"
    }"#;
    let sub_acct: WsV2SubscribeParams = serde_json::from_str(sub_reversed).unwrap();
    assert!(sub_acct.is_account());
    assert_eq!(sub_acct.topic_id(), "account.42");

    let sub_pub_reversed = r#"{
      "selector": { "market": "BTC-USD", "depth": "1" },
      "scope": "orderbooks"
    }"#;
    let sub_pub: WsV2SubscribeParams = serde_json::from_str(sub_pub_reversed).unwrap();
    assert!(sub_pub.is_orderbooks());
    assert_eq!(sub_pub.topic_id(), "orderbooks.1.BTC-USD");

    // 3. WsV2Request with `params` before `method` (doubly reversed) and via serde_json::Value.
    let req_reversed = r#"{
      "params": {
        "selector": { "market": "BTC-USD", "depth": "1" },
        "scope": "orderbooks"
      },
      "id": 7,
      "method": "subscribe",
      "jsonrpc": "2.0"
    }"#;
    let req: WsV2Request = serde_json::from_str(req_reversed).unwrap();
    assert_eq!(req.id(), WsV2RpcId::new(7));
    assert_eq!(req.method(), WsV2Method::Subscribe);
    let req_val: serde_json::Value = serde_json::from_str(req_reversed).unwrap();
    let req_from_val: WsV2Request = serde_json::from_value(req_val).unwrap();
    assert_eq!(req_from_val, req);

    let ping_reversed = r#"{"params":{},"id":8,"method":"ping","jsonrpc":"2.0"}"#;
    let ping: WsV2Request = serde_json::from_str(ping_reversed).unwrap();
    assert_eq!(ping.method(), WsV2Method::Ping);

    let ping_bad_params = r#"{"params":{"extra":1},"id":8,"method":"ping","jsonrpc":"2.0"}"#;
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<WsV2Request>(ping_bad_params).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(
      serde_json::from_str::<WsV2Request>(ping_bad_params)
        .unwrap()
        .method(),
      WsV2Method::Ping
    );

    // 4. WsV2AccountMessage with `data` before `type` and via serde_json::Value.
    let v2_reversed = r#"{
      "data": {
        "id": "wd-rev",
        "accountId": 42,
        "asset": "USD",
        "amount": "250.0",
        "fee": "0.5",
        "status": "READY_FOR_CLAIM",
        "timestamp": 1797008400700
      },
      "error": null,
      "isSnapshot": false,
      "seq": 1,
      "subscription": "account.42",
      "ts": 1797008400701,
      "type": "ACCOUNT.WITHDRAWAL"
    }"#;
    let v2_msg: WsV2AccountMessage = serde_json::from_str(v2_reversed).unwrap();
    assert_eq!(
      v2_msg.payload().unwrap_withdrawal_ref().status(),
      &WithdrawalStatus::ReadyForClaim
    );
    let v2_val: serde_json::Value = serde_json::from_str(v2_reversed).unwrap();
    let v2_from_val: WsV2AccountMessage = serde_json::from_value(v2_val).unwrap();
    assert_eq!(v2_from_val, v2_msg);

    // Buffered inner map must preserve strict-serde unknown-field and duplicate-key checks.
    let v2_extra_inner = r#"{
      "data": {
        "id": "wd-rev",
        "accountId": 42,
        "asset": "USD",
        "amount": "250.0",
        "status": "READY_FOR_CLAIM",
        "timestamp": 1797008400700,
        "unexpected": true
      },
      "isSnapshot": false,
      "seq": 1,
      "subscription": "account.42",
      "ts": 1797008400701,
      "type": "ACCOUNT.WITHDRAWAL"
    }"#;
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<WsV2AccountMessage>(v2_extra_inner).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(serde_json::from_str::<WsV2AccountMessage>(v2_extra_inner).is_ok());

    let v2_dup_inner = r#"{
      "data": {
        "id": "wd-1",
        "id": "wd-2",
        "accountId": 42,
        "asset": "USD",
        "amount": "250.0",
        "status": "READY_FOR_CLAIM",
        "timestamp": 1797008400700
      },
      "isSnapshot": false,
      "seq": 1,
      "subscription": "account.42",
      "ts": 1797008400701,
      "type": "ACCOUNT.WITHDRAWAL"
    }"#;
    assert!(serde_json::from_str::<WsV2AccountMessage>(v2_dup_inner).is_err());
  }
}
