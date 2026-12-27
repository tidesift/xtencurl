#![cfg(all(feature = "std", feature = "serde"))]

use core::str::FromStr;

use xtencurl_proto::{
  ApiKey, ApiKeySource, DecodeError, DefaultJsonCodec, EncodeError, EncodedBody, EncodedRequest,
  EndpointConfigError, EndpointOptions, EndpointUrlError, EndpointUrlField, Endpoints,
  ExtendedRateLimiter, HttpMethod, HttpOperation, HttpStatusError, JsonCodec, JsonError, Network,
  NonceGenerator, OrderSettlementInput, Paginated, RateLimitBucket, RateLimitBudget,
  RateLimitConfig, RateLimitTier, SettlementSigner, TransferSettlementInput,
  WithdrawalSettlementInput,
  http::{
    account::{
      GetAccountInfo, GetAccountTrades, GetAccounts, GetAssetOperations, GetBalance, GetLeverage,
      GetOpenOrders, GetOrderById, GetOrdersByExternalId, GetOrdersHistory, GetPositions,
      GetPositionsHistory, GetRebatesStats, GetSpotBalances, GetTradingFees, GetUserFundingHistory,
      UpdateAccountInfo, UpdateLeverage,
    },
    body::QueryBuilder,
    builder::{GetBuilderDashboard, GetBuilderTrades},
    codec::{decode_extended_empty, decode_extended_paginated, decode_extended_response},
    info::{
      GetAssetPrice, GetAssets, GetCandles, GetExchangeSettings, GetFundingHistory,
      GetInterestRateCurves, GetLatestInterestRateCurves, GetMarketStats, GetMarkets,
      GetMarketsStats, GetOpenInterests, GetOrderBook, GetPublicTrades, GetStarknetConfig,
      GetSystemStatus, GetVaultPerformance, GetVaultSummary,
    },
    order::{
      CancelOrderByExternalId, CancelOrderById, MassCancelOrders, PlaceOrder, PlaceRfqOrder,
      SetDeadMansSwitch,
    },
    transfer::{
      CommitBridgeQuote, CreateTransfer, CreateWithdrawal, GetBridgeConfig, GetBridgeQuote,
    },
  },
  is_valid_withdrawal_expiry, order_settlement_expiry_secs, transfer_settlement_expiry_secs,
  withdrawal_settlement_expiry_secs,
  ws::{
    L2BookError, L2BookState, WsHandshakeRequest, WsSessionConfig, WsV1AccountEvent, WsV1Session,
    WsV1State, WsV2Event, WsV2InboundFrame, WsV2PushMessage, WsV2RpcSession, WsV2State,
    decode_ws_v2_frame, encode_ws_v2_request_with,
  },
};
use xtencurl_types::{
  AccountId, ApiError, AssetName, AssetOperationStatus, AssetOperationType, BuilderId,
  CandleInterval, CandleType, Cursor, Decimal, Empty, EnvelopeError, ErrorCode, ExternalOrderId,
  MarketName, MarketStatus, MarketType, Nonce, OpenInterestInterval, OrderId, OrderSortBy,
  OrderType, Pagination, PositionSide, SelfTradeProtectionLevel, Side, StarkFeltHex, ThinVec,
  TimeInForce, TimestampMs, TimestampSec, TradeType, Utf8Bytes, VaultId, WsOrderBookEventType,
  WsV2PriceType,
  ids::MAX_SAFE_NONCE,
  rest::{
    account::{LeverageSetting, UpdateAccountInfoRequest},
    order::{MassCancelRequest, NewOrderRequest, StarkSettlement, StarkSignature},
    transfer::{
      StarkTransferSettlement, StarkWithdrawalExpiration, StarkWithdrawalSettlement,
      TransferRequest, WithdrawalRequest, WithdrawalResponse,
    },
  },
  ws::{
    v1::{WsOrderBookData, WsV1Envelope, WsV1OrderbooksStream, WsV1Stream},
    v2::{
      WsV2MarketSelector, WsV2PricesSelector, WsV2PushEnvelope, WsV2Request, WsV2Response,
      WsV2RpcId, WsV2SubscribeParams,
    },
  },
};

struct BadUtf8Codec;

impl JsonCodec for BadUtf8Codec {
  fn encode_vec<T: serde::Serialize + ?Sized>(&self, _value: &T) -> Result<Vec<u8>, JsonError> {
    Ok(vec![0xff, 0xfe])
  }

  fn decode_slice<T: serde::de::DeserializeOwned>(&self, _bytes: &[u8]) -> Result<T, JsonError> {
    Err(
      DefaultJsonCodec::default()
        .decode_slice::<u8>(b"{")
        .unwrap_err(),
    )
  }
}

struct MockSigner;

impl SettlementSigner for MockSigner {
  type Error = &'static str;

  fn sign_order(&self, input: &OrderSettlementInput) -> Result<StarkSettlement, Self::Error> {
    Ok(StarkSettlement::new(
      StarkSignature::new(
        StarkFeltHex::try_new("0x1").unwrap(),
        StarkFeltHex::try_new("0x2").unwrap(),
      ),
      StarkFeltHex::try_new("0x3").unwrap(),
      input.vault_id(),
    ))
  }

  fn sign_transfer(
    &self,
    input: &TransferSettlementInput,
  ) -> Result<StarkTransferSettlement, Self::Error> {
    Ok(StarkTransferSettlement::new(
      input.amount_scaled(),
      input.asset_id().clone(),
      input.expiration_timestamp(),
      input.nonce(),
      input.receiver_position_id(),
      input.receiver_public_key().clone(),
      input.sender_position_id(),
      input.sender_public_key().clone(),
      StarkSignature::new(
        StarkFeltHex::try_new("0x1").unwrap(),
        StarkFeltHex::try_new("0x2").unwrap(),
      ),
    ))
  }

  fn sign_withdrawal(
    &self,
    input: &WithdrawalSettlementInput,
  ) -> Result<StarkWithdrawalSettlement, Self::Error> {
    Ok(StarkWithdrawalSettlement::new(
      input.recipient().clone(),
      input.position_id(),
      input.collateral_id().clone(),
      input.amount_scaled(),
      StarkWithdrawalExpiration::new(input.expiration_timestamp()),
      input.salt(),
      StarkSignature::new(
        StarkFeltHex::try_new("0x1").unwrap(),
        StarkFeltHex::try_new("0x2").unwrap(),
      ),
    ))
  }
}

fn sample_market_stats_json() -> &'static str {
  r#"{
    "dailyVolume": "1000",
    "dailyVolumeBase": "10",
    "dailyPriceChange": "5",
    "dailyPriceChangePercentage": "0.01",
    "dailyLow": "90000",
    "dailyHigh": "95000",
    "lastPrice": "92400",
    "askPrice": "92401",
    "bidPrice": "92400",
    "markPrice": "92400.5",
    "indexPrice": "92400.2",
    "fundingRate": "0.00001",
    "nextFundingRate": 1797008400000,
    "openInterest": "500000",
    "openInterestBase": "5",
    "deleverageLevels": {
      "shortPositions": [{"level": 1, "rankingLowerBound": "0.2"}],
      "longPositions": [{"level": 1, "rankingLowerBound": "0.2"}]
    }
  }"#
}

fn sample_market_json(stats: &str, is_rfq: Option<bool>) -> String {
  let rfq = match is_rfq {
    Some(true) => r#","isRfq":true"#,
    Some(false) => r#","isRfq":false"#,
    None => "",
  };
  format!(
    r#"{{
      "name":"BTC-USD","assetName":"BTC","assetPrecision":4,"collateralAssetName":"USD",
      "collateralAssetPrecision":6,"active":true,"status":"ACTIVE","type":"PERPETUAL"{rfq},
      "marketStats":{stats},
      "tradingConfig":{{"minOrderSize":"0.001","minOrderSizeChange":"0.001","minPriceChange":"0.1","maxMarketOrderValue":"1000","maxLimitOrderValue":"1000","maxPositionValue":"1000","maxLeverage":"10","maxNumOrders":"100","limitPriceCap":"0.05","limitPriceFloor":"0.05","riskFactorConfig":[]}},
      "l2Config":{{"type":"STARKX","collateralId":"0x1","collateralResolution":1000000,"syntheticId":"0x2","syntheticResolution":10000}}
    }}"#
  )
}

fn sample_order_json() -> &'static str {
  r#"{
    "id": 1001,
    "accountId": 42,
    "externalId": "ext-1",
    "market": "BTC-USD",
    "type": "LIMIT",
    "side": "BUY",
    "status": "NEW",
    "price": "92000",
    "qty": "0.1",
    "reduceOnly": false,
    "postOnly": true,
    "createdTime": 1700000000000,
    "updatedTime": 1700000000001
  }"#
}

fn sample_new_order_request() -> NewOrderRequest {
  NewOrderRequest::new(
    ExternalOrderId::from("ext-1"),
    MarketName::from("BTC-USD"),
    OrderType::Limit,
    Side::Buy,
    Decimal::from_str("0.1").unwrap(),
    Decimal::from_str("92000.0").unwrap(),
    TimeInForce::Gtt,
    TimestampMs::new(1_797_100_000_000),
    Decimal::from_str("0.00025").unwrap(),
    Nonce::try_new(42).unwrap(),
    SelfTradeProtectionLevel::Account,
  )
}

#[test]
fn network_endpoints_auth_nonce_error_and_rate_limit_coverage() {
  // Network methods for both Mainnet and Testnet.
  for net in [Network::Mainnet, Network::Testnet] {
    assert!(!net.rest_base_url().is_empty());
    assert!(!net.ws_host_url().is_empty());
    assert!(!net.ws_v1_base_url().is_empty());
    assert!(!net.ws_v2_rpc_url().is_empty());
    assert!(!net.onboarding_base_url().is_empty());
    assert!(!net.eip712_signing_domain().is_empty());
    assert_eq!(net.starknet_domain().name(), "Perpetuals");
    assert_eq!(net.to_string(), net.as_str());
    let j = serde_json::to_string(&net).unwrap();
    assert_eq!(serde_json::from_str::<Network>(&j).unwrap(), net);
  }
  assert!(Network::Mainnet.is_mainnet());
  assert!(Network::Testnet.is_testnet());

  // Endpoints & EndpointOptions error paths.
  let ep = Endpoints::official(Network::Testnet);
  assert_eq!(ep.starknet_domain(), Network::Testnet.starknet_domain());
  assert_eq!(
    ep.eip712_signing_domain(),
    Network::Testnet.eip712_signing_domain()
  );
  assert_eq!(ep.user_agent_bytes().as_str(), ep.user_agent());

  let bad_v2 = EndpointOptions::official(Network::Mainnet)
    .with_ws_v2_rpc_url("https://not-ws.example")
    .resolve()
    .unwrap_err();
  assert_eq!(bad_v2.field(), EndpointUrlField::WsV2RpcUrl);
  assert!(bad_v2.field().is_ws_v2_rpc_url());
  assert_eq!(bad_v2.field().as_str(), "ws_v2_rpc_url");
  assert!(!bad_v2.to_string().is_empty());

  let bad_host = EndpointOptions::official(Network::Mainnet)
    .with_ws_host_url("https://not-ws.example")
    .resolve()
    .unwrap_err();
  assert_eq!(bad_host.field(), EndpointUrlField::WsHostUrl);
  assert!(bad_host.field().is_ws_host_url());

  let _ = EndpointConfigError::new(EndpointUrlField::RestBaseUrl, EndpointUrlError::Empty);
  assert!(EndpointUrlField::RestBaseUrl.is_rest_base_url());
  assert!(EndpointUrlField::UserAgent.is_user_agent());

  // Auth: ApiKey, ApiKeySource impls, settlement inputs & SettlementSigner.
  let key = ApiKey::try_new("my-secret").unwrap();
  assert!(ApiKey::try_new("bad\tkey").is_err());
  let key_ref: &ApiKey = &key;
  assert_eq!(ApiKeySource::api_key(&key), Some(&key));
  assert_eq!(ApiKeySource::api_key(&key_ref), Some(&key));
  assert_eq!(ApiKeySource::api_key(&Some(key.clone())), Some(&key));
  assert_eq!(ApiKeySource::api_key(&None::<ApiKey>), None);
  assert_eq!(ApiKeySource::api_key(&()), None);

  let order_in = OrderSettlementInput::new(
    Network::Testnet,
    MarketName::from("BTC-USD"),
    Side::Buy,
    Decimal::ONE,
    Decimal::from(90_000_u32),
    Decimal::from_str("0.0005").unwrap(),
    TimestampMs::new(1_700_000_000_000),
    Nonce::try_new(1).unwrap(),
    VaultId::new(10),
  );
  assert_eq!(
    order_in.effective_fee_rate(),
    Some(Decimal::from_str("0.0005").unwrap())
  );
  let overflow_in = OrderSettlementInput::new(
    Network::Mainnet,
    MarketName::from("BTC-USD"),
    Side::Sell,
    Decimal::ONE,
    Decimal::ONE,
    Decimal::from_parts(u32::MAX, u32::MAX, u32::MAX, false, 0),
    TimestampMs::new(1_000),
    Nonce::try_new(2).unwrap(),
    VaultId::new(11),
  )
  .with_builder_fee(Decimal::ONE);
  assert_eq!(overflow_in.effective_fee_rate(), None);

  let transfer_in = TransferSettlementInput::new(
    Network::Mainnet,
    1_000_000,
    StarkFeltHex::try_new("0x1").unwrap(),
    VaultId::new(1),
    StarkFeltHex::try_new("0x2").unwrap(),
    VaultId::new(2),
    StarkFeltHex::try_new("0x3").unwrap(),
    TimestampSec::new(1_700_000_000),
    Nonce::try_new(3).unwrap(),
  );
  let wd_in = WithdrawalSettlementInput::new(
    Network::Mainnet,
    StarkFeltHex::try_new("0x4").unwrap(),
    VaultId::new(1),
    StarkFeltHex::try_new("0x1").unwrap(),
    500_000,
    TimestampSec::new(1_700_000_000),
    Nonce::try_new(4).unwrap(),
  );
  let signer = MockSigner;
  assert_eq!(
    signer.sign_order(&order_in).unwrap().collateral_position(),
    VaultId::new(10)
  );
  assert_eq!(
    signer.sign_transfer(&transfer_in).unwrap().amount(),
    1_000_000
  );
  assert_eq!(signer.sign_withdrawal(&wd_in).unwrap().amount(), 500_000);

  // NonceGenerator & expiry overflow paths.
  let mut nonce_gen = NonceGenerator::default();
  assert_eq!(nonce_gen.next_value(), 1);
  assert_eq!(nonce_gen.next_nonce().get(), 1);
  let mut over = NonceGenerator::starting_at(Nonce::new(MAX_SAFE_NONCE + 1));
  assert_eq!(over.next_nonce().get(), 1);
  assert_eq!(order_settlement_expiry_secs(TimestampMs::new(-1)), None);
  assert!(order_settlement_expiry_secs(TimestampMs::new(i64::MAX)).is_some());
  assert_eq!(
    withdrawal_settlement_expiry_secs(TimestampSec::new(i64::MAX)),
    None
  );
  assert_eq!(
    transfer_settlement_expiry_secs(TimestampSec::new(i64::MAX)),
    None
  );
  assert!(!is_valid_withdrawal_expiry(
    TimestampSec::new(i64::MAX),
    TimestampSec::new(i64::MIN)
  ));

  // DecodeError predicates across all variants.
  let api_429 = DecodeError::Envelope(EnvelopeError::Api(ApiError::new(
    ErrorCode::RATE_LIMITED,
    "slow down",
  )));
  assert!(api_429.api_error().is_some());
  assert_eq!(api_429.error_code(), Some(ErrorCode::RATE_LIMITED));
  assert!(api_429.is_rate_limited());
  assert!(!api_429.is_auth_error());

  let api_auth = DecodeError::Envelope(EnvelopeError::Api(ApiError::new(
    ErrorCode::UNAUTHORIZED,
    "no auth",
  )));
  assert!(api_auth.is_auth_error());
  assert!(!api_auth.is_rate_limited());

  let http_429 = DecodeError::HttpStatus(HttpStatusError::from_bytes(429, b"too many"));
  assert!(http_429.api_error().is_none());
  assert_eq!(http_429.error_code(), None);
  assert!(http_429.is_rate_limited());
  assert!(!http_429.is_auth_error());

  let http_500 = DecodeError::HttpStatus(HttpStatusError::from_bytes(500, b"err"));
  assert!(!http_500.is_rate_limited());
  assert!(!http_500.is_auth_error());

  let unexpected = DecodeError::UnexpectedResponse("bad");
  assert!(!unexpected.is_rate_limited());
  assert!(!unexpected.is_auth_error());

  // Rate limit types & edge branches.
  for tier in [
    RateLimitTier::Standard,
    RateLimitTier::Tier1,
    RateLimitTier::Tier2,
    RateLimitTier::Tier3,
  ] {
    assert_eq!(tier.to_string(), tier.as_str());
    let j = serde_json::to_string(&tier).unwrap();
    assert_eq!(serde_json::from_str::<RateLimitTier>(&j).unwrap(), tier);
  }
  for bucket in [RateLimitBucket::General, RateLimitBucket::RfqOrder] {
    assert_eq!(bucket.to_string(), bucket.as_str());
    let j = serde_json::to_string(&bucket).unwrap();
    assert_eq!(serde_json::from_str::<RateLimitBucket>(&j).unwrap(), bucket);
  }
  assert_eq!(
    RateLimitConfig::default(),
    RateLimitConfig::standard_default()
  );

  // window_ms == 0 normalizes to 1; max_weight == 0 rejects non-zero weight; weight == 0 passes.
  let mut zero_win = RateLimitBudget::new(RateLimitConfig::new(5, 0), 100);
  assert_eq!(zero_win.config().window_ms(), 1);
  assert_eq!(zero_win.try_acquire(0, 100), Ok(()));
  let mut zero_cap = RateLimitBudget::new(RateLimitConfig::new(0, 1_000), 100);
  assert_eq!(zero_cap.try_acquire(1, 100), Err(1_000));

  let mut budget = RateLimitBudget::for_tier(RateLimitTier::Standard, 1_000);
  budget.record_rate_limited(1_000, 5_000);
  assert_eq!(budget.available(2_000), 0);
  // Shorter cooldown does not shorten an already longer block.
  budget.record_rate_limited(2_000, 1_000);
  assert_eq!(budget.cooldown_remaining_ms(2_000), 4_000);

  // ExtendedRateLimiter all 4 match arms for RfqOrder + record_rate_limited on both buckets.
  let mut limiter = ExtendedRateLimiter::for_tier(RateLimitTier::Tier1, 0);
  assert_eq!(limiter.try_acquire(RateLimitBucket::RfqOrder, 1, 0), Ok(()));
  limiter.record_rate_limited(RateLimitBucket::General, 100, 3_000);
  // General blocked (3000), RFQ ok -> Err(3000)
  assert_eq!(
    limiter.try_acquire(RateLimitBucket::RfqOrder, 1, 100),
    Err(3_000)
  );
  limiter.record_rate_limited(RateLimitBucket::RfqOrder, 100, 5_000);
  // Both blocked -> Err(max(3000, 5000)) = Err(5000)
  assert_eq!(
    limiter.try_acquire(RateLimitBucket::RfqOrder, 1, 100),
    Err(5_000)
  );
  // After general unblocks (t=3100), RFQ still blocked (2000) -> Err(2000)
  assert_eq!(
    limiter.try_acquire(RateLimitBucket::RfqOrder, 1, 3_100),
    Err(2_000)
  );
}

#[test]
fn http_codec_query_builder_and_encoded_request_coverage() {
  // QueryBuilder with None options.
  let mut qb = QueryBuilder::new("/p");
  qb.push_opt_str("a", None)
    .push_opt_display::<u32>("b", None)
    .push_str("c", "1")
    .push_display("d", 2u32);
  assert_eq!(qb.finish(), "/p?c=1&d=2");

  // EncodedRequest methods & Debug redaction.
  let key = ApiKey::try_new("top-secret-key").unwrap();
  let ep = Endpoints::official(Network::Mainnet);
  let req = EncodedRequest::new(
    HttpMethod::Post,
    "/api/v1/test",
    EncodedBody::Json(b"{}".to_vec()),
    2,
    RateLimitBucket::RfqOrder,
  );
  assert_eq!(req.weight(), 2);
  assert_eq!(req.body_bytes(), b"{}");
  assert_eq!(req.body().as_bytes(), b"{}");
  assert_eq!(
    req.full_url(&ep),
    "https://api.starknet.extended.exchange/api/v1/test"
  );
  assert!(req.clone().with_user_agent("   ").is_err());
  assert!(req.clone().with_user_agent("bad\nua").is_err());
  let authed = req.with_user_agent("custom/1").unwrap().with_api_key(&key);
  let dbg = format!("{authed:?}");
  assert!(!dbg.contains("top-secret-key"));
  assert!(dbg.contains("[REDACTED]"));
  assert_eq!(authed.into_body(), EncodedBody::Json(b"{}".to_vec()));

  // Paginated helpers.
  let p = Paginated::new(
    vec![1u32, 2],
    Some(Pagination::new(Some(Cursor::new(5)), 2)),
  );
  assert_eq!(p.data().len(), 2);
  assert_eq!(p.pagination().unwrap().count(), 2);
  let (d, pag) = p.clone().into_parts();
  assert_eq!(d, vec![1, 2]);
  assert!(pag.is_some());
  assert_eq!(p.into_data(), vec![1, 2]);

  // Codec edge cases (decode_extended_response, decode_extended_paginated, decode_extended_empty).
  let codec = DefaultJsonCodec::default();
  assert!(matches!(
    decode_extended_response::<_, u32>(&codec, 200, br#"{"status":"OK"}"#),
    Err(DecodeError::Envelope(EnvelopeError::MissingData))
  ));
  assert!(matches!(
    decode_extended_response::<_, u32>(&codec, 200, br#"{"status":"ERROR"}"#),
    Err(DecodeError::Envelope(EnvelopeError::UnexpectedErrorStatus))
  ));
  assert!(matches!(
    decode_extended_response::<_, u32>(&codec, 400, br#"{"status":"OK"}"#),
    Err(DecodeError::HttpStatus(_))
  ));
  assert!(matches!(
    decode_extended_response::<_, u32>(&codec, 502, b"{not valid json"),
    Err(DecodeError::HttpStatus(_))
  ));

  let pag_ok: Paginated<u32> = decode_extended_paginated(
    &codec,
    200,
    br#"{"status":"OK","data":7,"pagination":{"cursor":10,"count":1}}"#,
  )
  .unwrap();
  assert_eq!(*pag_ok.data(), 7);
  assert_eq!(pag_ok.pagination().unwrap().cursor(), Some(Cursor::new(10)));
  assert!(matches!(
    decode_extended_paginated::<_, u32>(&codec, 200, br#"{"status":"OK"}"#),
    Err(DecodeError::Envelope(EnvelopeError::MissingData))
  ));
  assert!(matches!(
    decode_extended_paginated::<_, u32>(
      &codec,
      200,
      br#"{"status":"ERROR","error":{"code":1001,"message":"bad"}}"#
    ),
    Err(DecodeError::Envelope(EnvelopeError::Api(_)))
  ));
  assert!(matches!(
    decode_extended_paginated::<_, u32>(&codec, 200, br#"{"status":"ERROR"}"#),
    Err(DecodeError::Envelope(EnvelopeError::UnexpectedErrorStatus))
  ));
  assert!(matches!(
    decode_extended_paginated::<_, u32>(&codec, 401, b""),
    Err(DecodeError::HttpStatus(_))
  ));

  assert_eq!(decode_extended_empty(&codec, 204, b"   ").unwrap(), Empty);
  assert_eq!(
    decode_extended_empty(&codec, 200, br#"{"status":"OK","data":{}}"#).unwrap(),
    Empty
  );
  assert!(matches!(
    decode_extended_empty(&codec, 403, b"<html>denied</html>"),
    Err(DecodeError::HttpStatus(_))
  ));
  assert!(matches!(
    decode_extended_empty(
      &codec,
      400,
      br#"{"status":"ERROR","error":{"code":1147,"message":"empty filter"}}"#
    ),
    Err(DecodeError::Envelope(EnvelopeError::Api(_)))
  ));
}

#[test]
fn all_public_info_http_operations_encode_and_decode() {
  let stats = sample_market_stats_json();

  // GetMarkets
  let op = GetMarkets::new()
    .with_market_type(MarketType::Perpetual)
    .with_category(Utf8Bytes::copy_from_str("Crypto"))
    .with_status(MarketStatus::Active)
    .with_cursor(Cursor::new(1))
    .with_limit(10);
  let req = op.encode_request().unwrap();
  assert!(req.path_and_query().contains("type=PERPETUAL"));
  assert!(req.path_and_query().contains("category=Crypto"));
  assert!(req.path_and_query().contains("status=ACTIVE"));
  let market = sample_market_json(stats, Some(false));
  let market_body = format!(r#"{{"status":"OK","data":[{market}]}}"#);
  let mkts = op.decode_response(200, market_body.as_bytes()).unwrap();
  assert_eq!(mkts.data().len(), 1);
  assert!(mkts.data()[0].is_perpetual());
  assert!(!mkts.data()[0].is_spot());

  // GetMarketsStats (uses `marketStats` alias compatible with both main and live schema)
  let ms_op =
    GetMarketsStats::new().with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]));
  assert_eq!(
    ms_op.encode_request().unwrap().path_and_query(),
    "/api/v1/info/markets/stats?market=BTC-USD"
  );
  let ms_body =
    format!(r#"{{"status":"OK","data":[{{"market":"BTC-USD","marketStats":{stats}}}]}}"#);
  assert_eq!(
    ms_op
      .decode_response(200, ms_body.as_bytes())
      .unwrap()
      .len(),
    1
  );

  // GetMarketStats
  let m_op = GetMarketStats::new("BTC-USD");
  assert_eq!(
    m_op.encode_request().unwrap().path_and_query(),
    "/api/v1/info/markets/BTC-USD/stats"
  );
  let m_body = format!(r#"{{"status":"OK","data":{stats}}}"#);
  assert_eq!(
    m_op
      .decode_response(200, m_body.as_bytes())
      .unwrap()
      .last_price(),
    Decimal::from(92_400_u32)
  );

  // GetOrderBook
  let ob_op = GetOrderBook::new("BTC-USD");
  assert_eq!(
    ob_op.encode_request().unwrap().path_and_query(),
    "/api/v1/info/markets/BTC-USD/orderbook"
  );
  let ob = ob_op
    .decode_response(
      200,
      br#"{"status":"OK","data":{"market":"BTC-USD","bid":[{"qty":"1","price":"92000"}],"ask":[{"qty":"2","price":"92001"}]}}"#,
    )
    .unwrap();
  assert!(ob.best_bid().is_some());
  assert!(ob.best_ask().is_some());

  // GetPublicTrades
  let pt_op = GetPublicTrades::new("BTC-USD");
  assert_eq!(
    pt_op.encode_request().unwrap().path_and_query(),
    "/api/v1/info/markets/BTC-USD/trades"
  );
  let trades = pt_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"i":1,"m":"BTC-USD","S":"BUY","tT":"TRADE","T":1000,"p":"92000","q":"0.1"}]}"#,
    )
    .unwrap();
  assert_eq!(trades.len(), 1);

  // GetCandles
  let c_op = GetCandles::new("BTC-USD", CandleType::Trades, CandleInterval::Pt1m, 5);
  let candles = c_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"o":"92000","l":"91900","h":"92100","c":"92050","v":"10","T":1000}]}"#,
    )
    .unwrap();
  assert_eq!(candles.len(), 1);

  // GetFundingHistory
  let fh_op = GetFundingHistory::new("BTC-USD", TimestampMs::new(1), TimestampMs::new(2));
  let fh = fh_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"m":"BTC-USD","f":"0.00001","T":1000}]}"#,
    )
    .unwrap();
  assert_eq!(fh.data().len(), 1);

  // GetOpenInterests
  let oi_op = GetOpenInterests::new(
    "BTC-USD",
    OpenInterestInterval::P1d,
    TimestampMs::new(1),
    TimestampMs::new(2),
  )
  .with_cursor(Cursor::new(2))
  .with_limit(5);
  assert!(
    oi_op
      .encode_request()
      .unwrap()
      .path_and_query()
      .contains("interval=P1D")
  );
  let oi = oi_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"i":"500000","I":"5","t":1000}]}"#,
    )
    .unwrap();
  assert_eq!(oi.data().len(), 1);

  // GetAssets (uses legacy aliases compatible with both main and live schema)
  let a_op = GetAssets::new()
    .with_asset_type(MarketType::Spot)
    .with_names(ThinVec::from_slice(&[AssetName::from("USD")]));
  assert_eq!(
    a_op.encode_request().unwrap().path_and_query(),
    "/api/v1/info/assets?type=SPOT&name=USD"
  );
  let assets = a_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"id":1,"name":"USD","precision":6,"active":true,"isCollateral":true,"settlementExternalId":"0x1","settlementResolution":1000000,"l1Id":""}]}"#,
    )
    .unwrap();
  assert_eq!(assets.len(), 1);

  // GetAssetPrice
  let ap_op = GetAssetPrice::new("USD");
  assert_eq!(
    ap_op
      .decode_response(200, br#"{"status":"OK","data":"1.0"}"#)
      .unwrap(),
    Decimal::ONE
  );

  // GetSystemStatus (uses `status` alias compatible with both main and live schema)
  assert_eq!(
    GetSystemStatus.encode_request().unwrap().path_and_query(),
    "/api/v1/info/status"
  );
  let sys = GetSystemStatus
    .decode_response(200, br#"{"status":"OK","data":{"status":"OK"}}"#)
    .unwrap();
  assert_eq!(sys.status(), "OK");

  // GetExchangeSettings
  assert_eq!(
    GetExchangeSettings
      .encode_request()
      .unwrap()
      .path_and_query(),
    "/api/v1/info/settings"
  );
  let _ = GetExchangeSettings
    .decode_response(200, br#"{"status":"OK","data":{}}"#)
    .unwrap();

  // GetStarknetConfig
  assert_eq!(
    GetStarknetConfig.encode_request().unwrap().path_and_query(),
    "/api/v1/info/starknet"
  );
  let sc = GetStarknetConfig
    .decode_response(
      200,
      br#"{"status":"OK","data":{"name":"Perpetuals","version":"v0","chainId":"SN_MAIN","revision":1}}"#,
    )
    .unwrap();
  assert_eq!(sc.revision(), 1);

  // GetVaultSummary
  assert_eq!(
    GetVaultSummary.encode_request().unwrap().path_and_query(),
    "/api/v1/vault/public/summary"
  );
  let vs = GetVaultSummary
    .decode_response(
      200,
      br#"{"status":"OK","data":{"equity":"1000","walletBalance":"500","last30dApr":"0.1","lastMonthApr":"0.12","exposure":"100","numberOfDepositors":50,"ageDays":30,"profitShare":"0.1"}}"#,
    )
    .unwrap();
  assert_eq!(vs.age_days(), 30);

  // GetVaultPerformance, GetInterestRateCurves, GetLatestInterestRateCurves:
  // exercise encode_request + decode_response non-2xx path without coupling to response schema.
  let vp_op = GetVaultPerformance::new().with_interval(Utf8Bytes::copy_from_str("WEEK"));
  assert_eq!(
    vp_op.encode_request().unwrap().path_and_query(),
    "/api/v1/vault/public/performance?interval=WEEK"
  );
  assert!(vp_op.decode_response(503, b"").is_err());

  let irc_op = GetInterestRateCurves::new()
    .with_asset(AssetName::from("USD"))
    .with_start_time(TimestampMs::new(1))
    .with_end_time(TimestampMs::new(2))
    .with_limit(10);
  assert!(
    irc_op
      .encode_request()
      .unwrap()
      .path_and_query()
      .contains("/api/v1/interest/info/rate-curves?asset=USD")
  );
  assert!(irc_op.decode_response(503, b"").is_err());

  let lirc_op = GetLatestInterestRateCurves::new().with_asset(AssetName::from("USD"));
  assert_eq!(
    lirc_op.encode_request().unwrap().path_and_query(),
    "/api/v1/interest/info/latest-rate-curves?asset=USD"
  );
  assert!(lirc_op.decode_response(503, b"").is_err());
}

#[test]
fn all_private_account_order_transfer_and_builder_http_operations() {
  let ep = Endpoints::official(Network::Testnet);
  let key = ApiKey::try_new("test-api-key").unwrap();
  let ord = sample_order_json();

  // GetAccountInfo & UpdateAccountInfo & GetAccounts
  assert_eq!(
    GetAccountInfo
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/account/info"
  );
  let acct_json = r#"{"accountId":42,"description":"main","accountIndex":0,"status":"ACTIVE","l2Key":"0x1","l2Vault":1001}"#;
  let ai = GetAccountInfo
    .decode_response(
      200,
      format!(r#"{{"status":"OK","data":{acct_json}}}"#).as_bytes(),
    )
    .unwrap();
  assert_eq!(ai.account_id(), AccountId::new(42));

  let upd = UpdateAccountInfo::new(
    UpdateAccountInfoRequest::new().with_description(Utf8Bytes::copy_from_str("bot")),
  );
  assert_eq!(
    upd.encode_request_for(&ep, Some(&key)).unwrap().method(),
    HttpMethod::Patch
  );
  assert_eq!(upd.decode_response(204, b"").unwrap(), Empty);

  assert_eq!(
    GetAccounts
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/accounts"
  );
  let accts = GetAccounts
    .decode_response(
      200,
      format!(r#"{{"status":"OK","data":[{acct_json}]}}"#).as_bytes(),
    )
    .unwrap();
  assert_eq!(accts.len(), 1);

  // GetBalance & GetSpotBalances
  let bal = GetBalance
    .decode_response(
      200,
      br#"{"status":"OK","data":{"collateralName":"USD","balance":"100","equity":"100","availableForTrade":"90","availableForWithdrawal":"80","unrealisedPnl":"0","initialMargin":"10","marginRatio":"0.1","updatedTime":1000}}"#,
    )
    .unwrap();
  assert_eq!(bal.balance(), Decimal::from(100_u32));

  let sb_op = GetSpotBalances::new().with_account_id(AccountId::new(42));
  assert_eq!(
    sb_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/spot/balances?accountId=42"
  );
  let sbs = sb_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"asset":"BTCSPOT","balance":"0.5","updatedAt":1700000000}]}"#,
    )
    .unwrap();
  assert_eq!(sbs.len(), 1);

  // GetAssetOperations
  let ao_op = GetAssetOperations::new()
    .with_id(Utf8Bytes::copy_from_str("op-1"))
    .with_operation_types(ThinVec::from_slice(&[AssetOperationType::Deposit]))
    .with_statuses(ThinVec::from_slice(&[AssetOperationStatus::Completed]))
    .with_start_time(TimestampMs::new(1))
    .with_end_time(TimestampMs::new(2))
    .with_cursor(Cursor::new(3))
    .with_limit(5);
  let ao_req = ao_op.encode_request_for(&ep, Some(&key)).unwrap();
  assert!(ao_req.path_and_query().contains("type=DEPOSIT"));
  assert!(ao_req.path_and_query().contains("status=COMPLETED"));
  let aos = ao_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"id":"op-1","type":"DEPOSIT","status":"COMPLETED","amount":"10","asset":"USD","time":1,"accountId":42}]}"#,
    )
    .unwrap();
  assert_eq!(aos.data().len(), 1);

  // GetPositions & GetPositionsHistory
  let pos_op = GetPositions::new()
    .with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]))
    .with_side(PositionSide::Long);
  assert_eq!(
    pos_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/positions?market=BTC-USD&side=LONG"
  );
  let positions = pos_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"id":1,"accountId":42,"market":"BTC-USD","side":"LONG","leverage":"10","size":"0.1","value":"9000","openPrice":"90000","markPrice":"90100","unrealisedPnl":"10","realisedPnl":"0","createdAt":1,"updatedAt":2}]}"#,
    )
    .unwrap();
  assert_eq!(positions.len(), 1);

  let ph_op = GetPositionsHistory::new()
    .with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]))
    .with_side(PositionSide::Short)
    .with_cursor(Cursor::new(1))
    .with_limit(10);
  assert!(
    ph_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query()
      .contains("/api/v1/user/positions/history?")
  );
  let ph = ph_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"id":1,"accountId":42,"market":"BTC-USD","side":"SHORT","leverage":"5","size":"0.1","openPrice":"90000","realisedPnl":"5","createdTime":1}]}"#,
    )
    .unwrap();
  assert_eq!(ph.data().len(), 1);

  // GetOpenOrders, GetOrdersHistory, GetOrderById, GetOrdersByExternalId
  let oo = GetOpenOrders::new()
    .decode_response(
      200,
      format!(r#"{{"status":"OK","data":[{ord}]}}"#).as_bytes(),
    )
    .unwrap();
  assert_eq!(oo[0].id(), OrderId::new(1001));

  let oh_op = GetOrdersHistory::new()
    .with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]))
    .with_order_type(OrderType::Limit)
    .with_side(Side::Buy)
    .with_id(OrderId::new(1001))
    .with_external_id(ExternalOrderId::from("ext-1"))
    .with_sort_by(OrderSortBy::UpdatedAt)
    .with_cursor(Cursor::new(1))
    .with_limit(20);
  let oh_req = oh_op.encode_request_for(&ep, Some(&key)).unwrap();
  let query = oh_req.path_and_query().split_once('?').unwrap().1;
  assert!(query.split('&').any(|pair| pair == "sort=UPDATED_AT"));
  assert!(
    query
      .split('&')
      .all(|pair| pair.split('=').next() != Some("sortBy"))
  );
  let oh = oh_op
    .decode_response(
      200,
      format!(r#"{{"status":"OK","data":[{ord}]}}"#).as_bytes(),
    )
    .unwrap();
  assert_eq!(oh.data().len(), 1);

  let by_id = GetOrderById::new(OrderId::new(1001));
  assert_eq!(
    by_id
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/orders/1001"
  );
  let one = by_id
    .decode_response(200, format!(r#"{{"status":"OK","data":{ord}}}"#).as_bytes())
    .unwrap();
  assert_eq!(one.market().as_str(), "BTC-USD");

  let by_ext = GetOrdersByExternalId::new("ext-1");
  assert_eq!(
    by_ext
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/orders/external/ext-1"
  );
  let ext_list = by_ext
    .decode_response(
      200,
      format!(r#"{{"status":"OK","data":[{ord}]}}"#).as_bytes(),
    )
    .unwrap();
  assert_eq!(ext_list.len(), 1);

  // GetAccountTrades, GetUserFundingHistory, GetRebatesStats, GetLeverage, GetTradingFees
  let at_op = GetAccountTrades::new()
    .with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]))
    .with_trade_type(TradeType::Trade)
    .with_side(Side::Buy)
    .with_cursor(Cursor::new(1))
    .with_limit(10);
  assert!(
    at_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query()
      .contains("/api/v1/user/trades?")
  );
  let at = at_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"id":1,"accountId":42,"market":"BTC-USD","orderId":1001,"side":"BUY","price":"90000","qty":"0.1","value":"9000","fee":"1","tradeType":"TRADE","createdTime":1,"isTaker":false}]}"#,
    )
    .unwrap();
  assert_eq!(at.data().len(), 1);

  let ufh_op = GetUserFundingHistory::new()
    .with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]))
    .with_side(PositionSide::Long)
    .with_start_time(TimestampMs::new(1))
    .with_cursor(Cursor::new(2))
    .with_limit(10);
  assert!(
    ufh_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query()
      .contains("/api/v1/user/funding/history?")
  );
  let ufh = ufh_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"id":1,"accountId":42,"market":"BTC-USD","positionId":9,"side":"LONG","size":"0.1","markPrice":"90000","fundingRate":"0.0001","fundingFee":"0.9","paidTime":1}]}"#,
    )
    .unwrap();
  assert_eq!(ufh.data().len(), 1);

  assert_eq!(
    GetRebatesStats
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/rebates/stats"
  );
  let reb = GetRebatesStats
    .decode_response(200, br#"{"status":"OK","data":{"totalPaid":"12.5"}}"#)
    .unwrap();
  assert_eq!(reb.total_paid(), Decimal::from_str("12.5").unwrap());

  let gl_op = GetLeverage::new().with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]));
  assert_eq!(
    gl_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/leverage?market=BTC-USD"
  );
  let levs = gl_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"market":"BTC-USD","leverage":"10"}]}"#,
    )
    .unwrap();
  assert_eq!(levs.len(), 1);

  let tf_op = GetTradingFees::new().with_builder_id(BuilderId::new(1));
  let fees = tf_op
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"market":"BTC-USD","makerFeeRate":"0.0001","takerFeeRate":"0.0004"}]}"#,
    )
    .unwrap();
  assert_eq!(fees.len(), 1);

  // Order operations decode_response paths.
  let po = PlaceOrder::new(sample_new_order_request());
  let placed = po
    .decode_response(
      200,
      br#"{"status":"OK","data":{"id":99,"externalId":"ext-1"}}"#,
    )
    .unwrap();
  assert_eq!(placed.id(), OrderId::new(99));

  let prfq = PlaceRfqOrder::new(sample_new_order_request());
  let placed_rfq = prfq
    .decode_response(
      200,
      br#"{"status":"OK","data":{"id":100,"externalId":"ext-1"}}"#,
    )
    .unwrap();
  assert_eq!(placed_rfq.id(), OrderId::new(100));

  assert_eq!(
    CancelOrderById::new(OrderId::new(99))
      .decode_response(204, b"")
      .unwrap(),
    Empty
  );
  assert_eq!(
    CancelOrderByExternalId::new("ext-1")
      .decode_response(204, b"")
      .unwrap(),
    Empty
  );
  assert_eq!(
    MassCancelOrders::new(MassCancelRequest::new().with_cancel_all(true))
      .decode_response(200, br#"{"status":"OK"}"#)
      .unwrap(),
    Empty
  );
  let dms = SetDeadMansSwitch::new(60);
  assert_eq!(
    dms
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/deadmanswitch?countdownTime=60"
  );
  assert_eq!(dms.decode_response(204, b"").unwrap(), Empty);

  // Transfer & bridge operations.
  let sig = StarkSignature::new(
    StarkFeltHex::try_new("0x1").unwrap(),
    StarkFeltHex::try_new("0x2").unwrap(),
  );
  let tr_op = CreateTransfer::new(TransferRequest::new(
    VaultId::new(1),
    AccountId::new(10),
    VaultId::new(2),
    AccountId::new(20),
    Decimal::from(50_u32),
    AssetName::from("USD"),
    StarkTransferSettlement::new(
      50_000_000,
      StarkFeltHex::try_new("0x1").unwrap(),
      TimestampSec::new(1_800_000_000),
      Nonce::try_new(5).unwrap(),
      VaultId::new(2),
      StarkFeltHex::try_new("0x3").unwrap(),
      VaultId::new(1),
      StarkFeltHex::try_new("0x4").unwrap(),
      sig.clone(),
    ),
  ));
  assert_eq!(
    tr_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/transfer"
  );
  let tr_resp = tr_op
    .decode_response(
      200,
      br#"{"status":"OK","data":{"validSignature":true,"id":7}}"#,
    )
    .unwrap();
  assert!(tr_resp.valid_signature());

  let wd_op = CreateWithdrawal::new(WithdrawalRequest::new(
    AccountId::new(10),
    Decimal::from(25_u32),
    StarkWithdrawalSettlement::new(
      StarkFeltHex::try_new("0x5").unwrap(),
      VaultId::new(1),
      StarkFeltHex::try_new("0x1").unwrap(),
      25_000_000,
      StarkWithdrawalExpiration::new(TimestampSec::new(1_800_000_000)),
      Nonce::try_new(6).unwrap(),
      sig,
    ),
  ));
  assert_eq!(
    wd_op
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/withdrawal"
  );
  let wd_resp = wd_op
    .decode_response(200, br#"{"status":"OK","data":{"id":88}}"#)
    .unwrap();
  assert_eq!(wd_resp.id(), 88);

  assert_eq!(
    GetBridgeConfig
      .encode_request_for(&ep, Some(&key))
      .unwrap()
      .path_and_query(),
    "/api/v1/user/bridge/config"
  );
  let bc = GetBridgeConfig
    .decode_response(
      200,
      br#"{"status":"OK","data":{"chains":[{"chain":"ARB","contractAddress":"0x3600000000000000000000000000000000000000"}]}}"#,
    )
    .unwrap();
  assert_eq!(bc.chains().len(), 1);

  let bq = GetBridgeQuote::new("ARC", "ARB", Decimal::from(100_u32))
    .decode_response(200, br#"{"status":"OK","data":{"id":"q1","fee":"1.5"}}"#)
    .unwrap();
  assert_eq!(bq.id(), "q1");

  assert_eq!(
    CommitBridgeQuote::new("q1")
      .decode_response(204, b"")
      .unwrap(),
    Empty
  );

  // Builder operations (`GetBuilderDashboard` is public; `GetBuilderTrades` requires auth).
  assert_eq!(
    GetBuilderDashboard
      .encode_request_for(&ep, None)
      .unwrap()
      .path_and_query(),
    "/api/v1/info/builder/dashboard"
  );
  let bd = GetBuilderDashboard
    .decode_response(
      200,
      br#"{"status":"OK","data":{"total":[],"day":[],"week":[],"month":[],"daily":[]}}"#,
    )
    .unwrap();
  assert!(bd.total().is_empty());
  assert!(bd.day().is_empty());
  assert!(bd.week().is_empty());
  assert!(bd.month().is_empty());

  let bt = GetBuilderTrades::new()
    .decode_response(
      200,
      br#"{"status":"OK","data":[{"id":1,"market":"BTC-USD","price":"90000","qty":"0.1","value":"9000","time":1000}]}"#,
    )
    .unwrap();
  assert_eq!(bt.data().len(), 1);

  // UpdateLeverage getter.
  let ul = UpdateLeverage::new(LeverageSetting::new(
    MarketName::from("BTC-USD"),
    Decimal::from(5_u32),
  ));
  assert_eq!(ul.setting().leverage(), Decimal::from(5_u32));
}

#[test]
fn ws_v1_v2_sessions_decoders_and_l2_book_exhaustive() {
  // WsSessionConfig serde & WsHandshakeRequest Debug without api_key.
  let cfg = WsSessionConfig::default();
  let cfg_json = serde_json::to_string(&cfg).unwrap();
  assert_eq!(
    serde_json::from_str::<WsSessionConfig>(&cfg_json).unwrap(),
    cfg
  );
  let hs_no_key = WsHandshakeRequest::new(
    "wss://example.com".to_owned(),
    Utf8Bytes::copy_from_str("ua/1"),
    None,
  );
  assert_eq!(hs_no_key.user_agent(), "ua/1");
  assert!(format!("{hs_no_key:?}").contains("None"));

  // WsV1Session full lifecycle: disconnected, ping, server error, seq gap, account gap, silence=0.
  let mut v1 = WsV1Session::new(
    WsV1Stream::Orderbooks(WsV1OrderbooksStream::new()),
    WsSessionConfig::default().with_silence_timeout_ms(0),
  );
  assert_eq!(v1.config().silence_timeout_ms(), 0);
  assert_eq!(
    v1.stream(),
    &WsV1Stream::Orderbooks(WsV1OrderbooksStream::new())
  );
  assert_eq!(v1.poll_timeout(), None);
  v1.on_server_ping(100);
  assert_eq!(v1.last_ping_rx_ms(), None);

  v1.on_connected(100);
  assert_eq!(v1.poll_timeout(), None); // silence_timeout_ms == 0
  v1.on_server_ping(200);
  assert_eq!(v1.last_ping_rx_ms(), Some(200));

  let err_and_gap = v1
    .on_text_frame::<u32>(300, r#"{"data":1,"error":"boom","ts":1000,"seq":5}"#)
    .unwrap();
  assert_eq!(err_and_gap.len(), 3);
  assert!(err_and_gap[0].is_sequence_gap());
  assert!(err_and_gap[1].is_server_error());
  assert!(err_and_gap[2].is_message());

  v1.on_disconnected();
  assert_eq!(v1.state(), WsV1State::Disconnected);
  assert_eq!(v1.expected_seq(), 1);

  let mut v1_acct = WsV1Session::with_defaults(WsV1Stream::Account);
  v1_acct.on_connected(0);
  let acct_gap = v1_acct
    .on_account_frame(
      10,
      r#"{"type":"DEPOSIT","data":{"id":"d1","accountId":1,"asset":"USD","amount":"10","status":"PROCESSED","timestamp":1},"ts":1,"seq":3}"#,
    )
    .unwrap();
  assert_eq!(acct_gap.len(), 2);
  assert!(matches!(acct_gap[0], WsV1AccountEvent::SequenceGap(_)));

  // encode_ws_v2_request_with non-UTF-8 codec error.
  assert!(matches!(
    encode_ws_v2_request_with(&BadUtf8Codec, &WsV2Request::ping(WsV2RpcId::new(1))),
    Err(EncodeError::InvalidParameter(_))
  ));

  // decode_ws_v2_frame across ALL 10 WsV2PushMessage variants + OneOrMany array & bare forms.
  let pushes = [
    r#"{"type":"ORDERBOOKS.SNAPSHOT","data":{"m":"BTC-USD","b":[{"q":"1","p":"90000"}],"a":[{"q":"2","p":"90001"}]},"ts":10,"seq":0,"subscription":"orderbooks.BTC-USD"}"#,
    r#"{"type":"ORDERBOOKS.DELTA","data":{"m":"BTC-USD","b":[{"q":"1","p":"90000"}],"a":[]},"ts":11,"seq":1,"subscription":"orderbooks.BTC-USD"}"#,
    r#"{"type":"TRADES","data":{"i":1,"m":"BTC-USD","S":"BUY","tT":"TRADE","T":10,"p":"90000","q":"0.1"},"ts":12,"seq":2,"subscription":"trades.BTC-USD"}"#,
    r#"{"type":"TRADES","data":[{"i":2,"m":"BTC-USD","S":"SELL","tT":"TRADE","T":11,"p":"90001","q":"0.2"}],"ts":13,"seq":3,"subscription":"trades.BTC-USD"}"#,
    r#"{"type":"FUNDING_RATES","data":[{"m":"BTC-USD","f":"0.0001","T":10}],"ts":14,"seq":4,"subscription":"funding-rates.BTC-USD"}"#,
    r#"{"type":"PRICES.MP","data":{"m":"BTC-USD","p":"90000","ts":10},"ts":15,"seq":5,"subscription":"prices.mark.BTC-USD"}"#,
    r#"{"type":"PRICES.IP","data":{"m":"BTC-USD","p":"90001","ts":10},"ts":16,"seq":6,"subscription":"prices.index.BTC-USD"}"#,
    r#"{"type":"CANDLES","data":{"o":"90","l":"89","h":"91","c":"90.5","T":10},"ts":17,"seq":7,"subscription":"candles.mark.BTC-USD.PT1M"}"#,
    r#"{"type":"CANDLES","data":[{"o":"90","l":"89","h":"91","c":"90.5","T":10}],"ts":18,"seq":8,"subscription":"candles.mark.BTC-USD.PT1M"}"#,
    r#"{"type":"ACCOUNT.ORDER","data":{"orders":[]},"isSnapshot":true,"ts":19,"seq":9,"subscription":"account.1"}"#,
    r#"{"type":"TRADES","error":"bad topic","ts":20,"seq":10,"subscription":"trades.BTC-USD"}"#,
  ];
  for (idx, raw) in pushes.iter().enumerate() {
    let frame = decode_ws_v2_frame(raw).unwrap();
    let WsV2InboundFrame::Push(msg) = frame else {
      panic!("expected push at {idx}");
    };
    assert_eq!(msg.seq(), idx as u64);
    assert_eq!(msg.ts(), TimestampMs::new(10 + idx as i64));
    assert!(!msg.subscription().is_empty());
  }

  // Unknown WS v2 event type (allowed without strict-serde, rejected under strict-serde).
  let unk_frame = r#"{"type":"FUTURE.TOPIC","data":{},"ts":30,"seq":11,"subscription":"future.1"}"#;
  #[cfg(not(feature = "strict-serde"))]
  {
    let WsV2InboundFrame::Push(msg) = decode_ws_v2_frame(unk_frame).unwrap() else {
      panic!("expected unknown push");
    };
    assert!(matches!(&*msg, WsV2PushMessage::Unknown(_)));
    assert_eq!(msg.seq(), 11);
    assert_eq!(msg.ts(), TimestampMs::new(30));
    assert_eq!(msg.subscription(), "future.1");
    assert!(decode_ws_v2_frame(r#"{"type":"FUTURE.TOPIC","seq":1,"subscription":"a"}"#).is_err());
    assert!(decode_ws_v2_frame(r#"{"type":"FUTURE.TOPIC","ts":1,"subscription":"a"}"#).is_err());
    assert!(decode_ws_v2_frame(r#"{"type":"FUTURE.TOPIC","ts":1,"seq":1}"#).is_err());
  }
  #[cfg(feature = "strict-serde")]
  assert!(decode_ws_v2_frame(unk_frame).is_err());

  // Escaped error push string exercises owned-string visit path.
  let escaped_err =
    r#"{"type":"TRADES","error":"bad \"quote\"","ts":1,"seq":2,"subscription":"trades.BTC-USD"}"#;
  assert!(matches!(
    decode_ws_v2_frame(escaped_err).unwrap(),
    WsV2InboundFrame::Push(p) if matches!(*p, WsV2PushMessage::Error(ref e) if e.error() == r#"bad "quote""#)
  ));

  // Malformed WS v2 frames.
  for bad in [
    r#"{}"#,
    r#"{"type":"TRADES","error":123,"ts":1,"seq":1,"subscription":"a"}"#,
    r#"{"type":"TRADES","error":"x","seq":1,"subscription":"a"}"#,
    r#"{"type":"TRADES","error":"x","ts":1,"subscription":"a"}"#,
    r#"{"type":"TRADES","error":"x","ts":1,"seq":1}"#,
  ] {
    assert!(decode_ws_v2_frame(bad).is_err(), "expected error for {bad}");
  }

  // WsV2RpcSession full state machine branches.
  let cfg = WsSessionConfig::new(1_000, 500, 5_000, 2, 1);
  let mut sess = WsV2RpcSession::new(cfg, 0);
  assert_eq!(sess.config(), cfg);
  assert_eq!(sess.confirmed_subscription_count(), 0);
  assert_eq!(sess.pending_outbound_len(), 0);
  assert_eq!(sess.request_list_subscriptions(), None);
  assert_eq!(sess.request_ping(0), None);
  assert_eq!(sess.poll_outbound(0), None);
  assert_eq!(sess.poll_timeout(), None);
  assert!(sess.handle_timeout(10_000).is_empty());
  sess.on_server_ping(10); // disconnected no-op
  let _ = sess.handshake_request(&Endpoints::official(Network::Mainnet));

  let sub1 =
    WsV2SubscribeParams::Trades(WsV2MarketSelector::new().with_market(MarketName::from("BTC-USD")));
  let sub2 = WsV2SubscribeParams::Prices(WsV2PricesSelector::new(WsV2PriceType::Mark));
  let t1 = sess.subscribe(sub1.clone()).unwrap();
  assert_eq!(t1.as_str(), "trades.BTC-USD");
  // max_subscriptions == 1 rejects second distinct topic.
  assert!(matches!(
    sess.subscribe(sub2),
    Err(EncodeError::InvalidParameter(_))
  ));
  assert!(!sess.unsubscribe("nonexistent"));

  sess.on_connected(0);
  assert_eq!(sess.state(), WsV2State::Connected);
  assert_eq!(sess.pending_outbound_len(), 1);
  assert!(sess.poll_outbound(0).is_some()); // id=1 (budget 1/2)

  // List subscriptions + response with and without subscriptions list.
  let list_id = sess.request_list_subscriptions().unwrap();
  assert!(sess.poll_outbound(0).is_some()); // id=2 (budget 2/2)
  // Budget exhausted at t=0 -> next queued request waits.
  let ping_id = sess.request_ping(0).unwrap();
  assert_eq!(sess.request_ping(0), None); // ping already in flight
  assert!(sess.poll_outbound(0).is_none());

  // Subscribe ACK with omitted `subscription` falls back to pending topic!
  let sub_ack = sess
    .on_text_frame(
      10,
      r#"{"jsonrpc":"2.0","id":"1","result":{"method":"subscribe","status":"OK"}}"#,
    )
    .unwrap();
  assert!(matches!(&sub_ack[0], WsV2Event::Subscribed(t) if t.as_str() == "trades.BTC-USD"));
  assert!(sess.is_confirmed("trades.BTC-USD"));
  assert_eq!(sess.confirmed_subscription_count(), 1);

  // ListSubscriptions ACK with subscriptions list.
  let list_ev = sess
    .on_text_frame(
      20,
      &format!(
        r#"{{"jsonrpc":"2.0","id":"{}","result":{{"method":"list-subscriptions","status":"OK","subscriptions":["trades.BTC-USD"]}}}}"#,
        list_id.get()
      ),
    )
    .unwrap();
  assert!(matches!(&list_ev[0], WsV2Event::SubscriptionsListed(l) if l.len() == 1));
  // ListSubscriptions ACK with omitted subscriptions list.
  let list_empty = sess
    .on_text_frame(
      25,
      r#"{"jsonrpc":"2.0","id":"999","result":{"method":"list-subscriptions","status":"OK"}}"#,
    )
    .unwrap();
  assert!(matches!(&list_empty[0], WsV2Event::SubscriptionsListed(l) if l.is_empty()));

  // Ping timeout fires at 500ms; silence timeout fires at 5025ms.
  assert_eq!(sess.poll_timeout(), Some(500));
  let pt_evs = sess.handle_timeout(500);
  assert_eq!(pt_evs, vec![WsV2Event::PingTimeout]);
  let st_evs = sess.handle_timeout(5_025);
  assert_eq!(st_evs, vec![WsV2Event::SilenceTimeout]);

  // Server ping refreshes silence deadline.
  sess.on_server_ping(5_100);
  assert_eq!(sess.poll_timeout(), Some(10_100));

  // Pong arrives for in-flight ping + stray pong (rtt 0).
  let pong_ev = sess
    .on_text_frame(
      5_200,
      &format!(
        r#"{{"jsonrpc":"2.0","id":"{}","result":{{"method":"ping","status":"OK"}}}}"#,
        ping_id.get()
      ),
    )
    .unwrap();
  assert_eq!(pong_ev, vec![WsV2Event::Pong(5_200)]);
  let stray_pong = sess
    .on_text_frame(
      5_210,
      r#"{"jsonrpc":"2.0","id":"888","result":{"method":"ping","status":"OK"}}"#,
    )
    .unwrap();
  assert_eq!(stray_pong, vec![WsV2Event::Pong(0)]);

  // Auto-enqueued ping when client_ping_interval_ms elapses (last_ping_sent_ms=0, interval=1000).
  let _ = sess.handle_timeout(5_300);
  assert!(sess.pending_outbound_len() >= 1);

  // Error responses: JSON-RPC error, neither result nor error, result status ERROR.
  let rpc_err = sess
    .on_text_frame(
      5_310,
      r#"{"jsonrpc":"2.0","id":"77","error":{"code":-32602,"message":"bad params"}}"#,
    )
    .unwrap();
  assert!(
    matches!(&rpc_err[0], WsV2Event::RpcError(f) if f.code() == Some(ErrorCode::from(-32602)))
  );
  let empty_resp: WsV2Response = serde_json::from_str(r#"{"jsonrpc":"2.0","id":"78"}"#).unwrap();
  let empty_ev = sess.on_response(5_320, empty_resp);
  assert!(empty_ev[0].is_rpc_error());
  let status_err = sess
    .on_text_frame(
      5_330,
      r#"{"jsonrpc":"2.0","id":"79","result":{"method":"subscribe","status":"ERROR"}}"#,
    )
    .unwrap();
  assert!(status_err[0].is_rpc_error());

  // Sequence gap on push.
  let gap_ev = sess
    .on_text_frame(
      5_340,
      r#"{"type":"PRICES.MARK","data":{"m":"BTC-USD","p":"90000","ts":10},"ts":10,"seq":5,"subscription":"prices.mark.BTC-USD"}"#,
    )
    .unwrap();
  assert_eq!(gap_ev.len(), 2);
  assert!(gap_ev[0].is_sequence_gap());

  // Unsubscribe while connected + ACK with fallback to pending topic.
  assert!(sess.unsubscribe("trades.BTC-USD"));
  // Drain outbound to get unsubscribe request id, advancing past the 2 req/min budget.
  let mut unsub_id = None;
  let mut poll_ts = 120_000;
  while sess.pending_outbound_len() > 0 {
    if let Some(req) = sess.poll_outbound(poll_ts) {
      if req.method() == xtencurl_types::WsV2Method::Unsubscribe {
        unsub_id = Some(req.id());
      }
    } else {
      poll_ts += 60_000;
    }
  }
  let unsub_ack = sess
    .on_text_frame(
      120_010,
      &format!(
        r#"{{"jsonrpc":"2.0","id":"{}","result":{{"method":"unsubscribe","status":"OK"}}}}"#,
        unsub_id.unwrap().get()
      ),
    )
    .unwrap();
  assert!(matches!(&unsub_ack[0], WsV2Event::Unsubscribed(t) if t.as_str() == "trades.BTC-USD"));

  // Subscribe again while connected + disconnect + reconnect replay.
  let _ = sess.subscribe(sub1).unwrap();
  sess.on_disconnected();
  assert_eq!(sess.state(), WsV2State::Disconnected);
  assert_eq!(sess.desired_subscription_count(), 1);
  sess.on_connected(200_000);
  assert_eq!(sess.pending_outbound_len(), 1);

  // L2BookState full edge-case coverage.
  let mut book = L2BookState::new("BTC-USD");
  assert_eq!(book.market().as_str(), "BTC-USD");
  assert_eq!(book.mid_price(), None);
  assert_eq!(book.spread(), None);
  assert!(!book.is_bbo());
  assert_eq!(book.last_ts(), None);

  // Untagged depth="1" v1 envelope -> Snapshot + is_bbo=true.
  let bbo_env: WsV1Envelope<WsOrderBookData> = serde_json::from_str(
    r#"{"data":{"m":"BTC-USD","b":[{"q":"1.0","p":"90000"},{"q":"0","p":"89999"}],"a":[{"q":"2.0","p":"90001"},{"q":"0","p":"90002"}],"d":"1"},"ts":100,"seq":1}"#,
  )
  .unwrap();
  book.apply_ws_v1_envelope(&bbo_env).unwrap();
  assert!(book.is_bbo());
  assert_eq!(book.last_ts(), Some(TimestampMs::new(100)));
  assert_eq!(book.top_bids(5).len(), 1);
  assert_eq!(book.top_asks(5).len(), 1);
  assert_eq!(book.bids_desc().count(), 1);
  assert_eq!(book.asks_asc().count(), 1);

  // v1 envelope with non-book event_type ("MP") -> UnknownEventType.
  let mp_env: WsV1Envelope<WsOrderBookData> =
    serde_json::from_str(r#"{"type":"MP","data":{"m":"BTC-USD","b":[],"a":[]},"ts":101,"seq":2}"#)
      .unwrap();
  assert!(matches!(
    book.apply_ws_v1_envelope(&mp_env),
    Err(L2BookError::UnknownEventType(_))
  ));

  // v1 envelope with no event_type and not depth=1 -> MissingData.
  let untagged_env: WsV1Envelope<WsOrderBookData> =
    serde_json::from_str(r#"{"data":{"m":"BTC-USD","b":[],"a":[]},"ts":102,"seq":3}"#).unwrap();
  assert_eq!(
    book.apply_ws_v1_envelope(&untagged_env),
    Err(L2BookError::MissingData)
  );

  // v1 envelope falling back to data.t = "DELTA".
  let fallback_delta: WsV1Envelope<WsOrderBookData> = serde_json::from_str(
    r#"{"data":{"t":"DELTA","m":"BTC-USD","b":[{"q":"0.5","p":"90000"}],"a":[]},"ts":103,"seq":4}"#,
  )
  .unwrap();
  book.apply_ws_v1_envelope(&fallback_delta).unwrap();
  assert_eq!(
    book.best_bid().unwrap().1,
    Decimal::from_str("1.5").unwrap()
  );

  // v2 push: Delta, MissingData, UnknownEventType.
  let v2_delta: WsV2PushEnvelope<WsOrderBookData> = serde_json::from_str(
    r#"{"type":"ORDERBOOKS.DELTA","data":{"m":"BTC-USD","b":[{"q":"1.0","p":"89900"}],"a":[{"q":"1.0","p":"90005"}]},"ts":104,"seq":5,"subscription":"orderbooks.BTC-USD"}"#,
  )
  .unwrap();
  book.apply_ws_v2_push(&v2_delta).unwrap();
  assert_eq!(book.top_bids(2)[0].0, Decimal::from(90_000_u32));
  assert_eq!(book.top_asks(2)[0].0, Decimal::from(90_001_u32));

  let v2_missing: WsV2PushEnvelope<WsOrderBookData> = serde_json::from_str(
    r#"{"type":"ORDERBOOKS.DELTA","ts":105,"seq":6,"subscription":"orderbooks.BTC-USD"}"#,
  )
  .unwrap();
  assert_eq!(
    book.apply_ws_v2_push(&v2_missing),
    Err(L2BookError::MissingData)
  );

  let v2_wrong_kind: WsV2PushEnvelope<WsOrderBookData> = serde_json::from_str(
    r#"{"type":"TRADES","data":{"m":"BTC-USD","b":[],"a":[]},"ts":106,"seq":7,"subscription":"trades.BTC-USD"}"#,
  )
  .unwrap();
  assert!(matches!(
    book.apply_ws_v2_push(&v2_wrong_kind),
    Err(L2BookError::UnknownEventType(_))
  ));

  // Arithmetic overflow on additive delta must leave book untouched!
  let max_snap: WsOrderBookData = serde_json::from_str(&format!(
    r#"{{"m":"BTC-USD","b":[{{"q":"{}","p":"90000"}}],"a":[]}}"#,
    Decimal::from_parts(u32::MAX, u32::MAX, u32::MAX, false, 0)
  ))
  .unwrap();
  book
    .apply_ws_orderbook(
      &WsOrderBookEventType::Snapshot,
      &max_snap,
      TimestampMs::new(200),
      8,
    )
    .unwrap();
  let overflow_delta: WsOrderBookData =
    serde_json::from_str(r#"{"m":"BTC-USD","b":[{"q":"1","p":"90000"}],"a":[]}"#).unwrap();
  assert_eq!(
    book.apply_ws_orderbook(
      &WsOrderBookEventType::Delta,
      &overflow_delta,
      TimestampMs::new(201),
      9
    ),
    Err(L2BookError::ArithmeticOverflow)
  );
  assert_eq!(book.last_seq(), Some(8));

  // Unknown WsOrderBookEventType variant.
  assert!(matches!(
    book.apply_ws_orderbook(
      &WsOrderBookEventType::from("CUSTOM"),
      &overflow_delta,
      TimestampMs::new(202),
      10
    ),
    Err(L2BookError::UnknownEventType(_))
  ));

  // Reset clears everything.
  book.reset();
  assert!(!book.has_snapshot());
  assert_eq!(book.bid_len(), 0);
  assert_eq!(book.ask_len(), 0);
  assert_eq!(book.last_seq(), None);
}

#[test]
fn market_requires_explicit_rfq_flag() {
  let op = GetMarkets::new();
  let stats = sample_market_stats_json();
  for is_rfq in [false, true] {
    let market = sample_market_json(stats, Some(is_rfq));
    let body = format!(r#"{{"status":"OK","data":[{market}]}}"#);
    let result = op.decode_response(200, body.as_bytes()).unwrap();
    assert_eq!(result.data().len(), 1);
    assert!(result.data()[0].is_perpetual());
    assert_eq!(result.data()[0].is_rfq(), is_rfq);
  }

  let market = sample_market_json(stats, None);
  let body = format!(r#"{{"status":"OK","data":[{market}]}}"#);
  assert!(op.decode_response(200, body.as_bytes()).is_err());
}

#[test]
fn withdrawal_response_accepts_exact_integer_id() {
  let codec = DefaultJsonCodec::default();
  let object = decode_extended_response::<_, WithdrawalResponse>(
    &codec,
    200,
    br#"{"status":"OK","data":{"id":7}}"#,
  )
  .unwrap();
  assert_eq!(object.id(), 7);
  assert_eq!(serde_json::to_string(&object).unwrap(), r#"{"id":7}"#);

  let invalid_bodies: &[&[u8]] = &[
    br#"{"status":"OK"}"#,
    br#"{"status":"OK","data":null}"#,
    br#"{"status":"OK","data":7.5}"#,
    br#"{"status":"OK","data":9223372036854775808}"#,
  ];
  for body in invalid_bodies {
    assert!(decode_extended_response::<_, WithdrawalResponse>(&codec, 200, body).is_err());
  }
  assert!(matches!(
    decode_extended_response::<_, WithdrawalResponse>(
      &codec,
      200,
      br#"{"status":"ERROR","error":{"code":1001,"message":"bad"}}"#
    ),
    Err(DecodeError::Envelope(EnvelopeError::Api(_)))
  ));
  assert!(matches!(
    decode_extended_response::<_, WithdrawalResponse>(
      &codec,
      400,
      br#"{"status":"OK","data":1820796462590083072}"#
    ),
    Err(DecodeError::HttpStatus(_))
  ));
  #[cfg(feature = "strict-serde")]
  assert!(
    decode_extended_response::<_, WithdrawalResponse>(
      &codec,
      200,
      br#"{"status":"OK","data":{"id":7,"unexpected":true}}"#
    )
    .is_err()
  );

  for (body, expected) in [
    (
      br#"{"status":"OK","data":1820796462590083072}"#.as_slice(),
      1_820_796_462_590_083_072_i64,
    ),
    (
      br#"{"status":"OK","data":1820796462590083073}"#.as_slice(),
      1_820_796_462_590_083_073_i64,
    ),
  ] {
    let response = decode_extended_response::<_, WithdrawalResponse>(&codec, 200, body).unwrap();
    assert_eq!(response.id(), expected);
  }
}

#[test]
fn leverage_update_accepts_documented_acknowledgement() {
  let op = UpdateLeverage::new(LeverageSetting::new(
    MarketName::from("BTC-USD"),
    Decimal::from(10_u32),
  ));
  assert_eq!(op.decode_response(204, b"").unwrap(), Empty);
  let empty_bodies: &[&[u8]] = &[
    br#"{"status":"OK"}"#,
    br#"{"status":"OK","data":null}"#,
    br#"{"status":"OK","data":{}}"#,
  ];
  for body in empty_bodies {
    assert_eq!(op.decode_response(200, body).unwrap(), Empty);
  }
  assert!(matches!(
    op.decode_response(
      200,
      br#"{"status":"ERROR","error":{"code":1001,"message":"bad"}}"#
    ),
    Err(DecodeError::Envelope(EnvelopeError::Api(_)))
  ));
  assert!(matches!(
    op.decode_response(400, br#"{"status":"OK","data":{}}"#),
    Err(DecodeError::HttpStatus(_))
  ));

  #[cfg(feature = "strict-serde")]
  {
    assert!(
      op.decode_response(
        200,
        br#"{"status":"OK","data":{"market":"BTC-USD","leverage":"10","unexpected":true}}"#
      )
      .is_err()
    );
    let cancel = CancelOrderById::new(OrderId::new(7));
    assert_eq!(
      cancel
        .decode_response(200, br#"{"status":"OK","data":{}}"#)
        .unwrap(),
      Empty
    );
    assert!(
      cancel
        .decode_response(200, br#"{"status":"OK","data":{"unexpected":true}}"#)
        .is_err()
    );
  }

  assert_eq!(
    op.decode_response(
      200,
      br#"{"status":"OK","data":{"market":"BTC-USD","leverage":"10"}}"#
    )
    .unwrap(),
    Empty
  );
}

#[test]
fn orders_history_encodes_sort_query() {
  let history = GetOrdersHistory::new()
    .with_sort_by(OrderSortBy::UpdatedAt)
    .with_cursor(Cursor::new(42))
    .with_limit(1);
  assert_eq!(
    history.encode_request().unwrap().path_and_query(),
    "/api/v1/user/orders/history?sort=UPDATED_AT&cursor=42&limit=1"
  );
  assert_eq!(
    GetOrdersHistory::new()
      .with_sort_by(OrderSortBy::Id)
      .with_cursor(Cursor::new(42))
      .with_limit(1)
      .encode_request()
      .unwrap()
      .path_and_query(),
    "/api/v1/user/orders/history?sort=ID&cursor=42&limit=1"
  );
  assert_eq!(
    GetOrdersHistory::new()
      .with_cursor(Cursor::new(42))
      .with_limit(1)
      .encode_request()
      .unwrap()
      .path_and_query(),
    "/api/v1/user/orders/history?cursor=42&limit=1"
  );
}

#[test]
fn decimal_deserialization_is_exact() {
  let scale_28: Decimal = serde_json::from_str(r#""0.0000000000000000000000000001""#).unwrap();
  assert_eq!(scale_28.scale(), 28);
  assert_eq!(
    serde_json::to_string(&scale_28).unwrap(),
    r#""0.0000000000000000000000000001""#
  );
  let trailing_zeros: Decimal = serde_json::from_str(r#""2.3000""#).unwrap();
  assert_eq!(trailing_zeros.scale(), 4);
  assert_eq!(
    serde_json::to_string(&trailing_zeros).unwrap(),
    r#""2.3000""#
  );
  assert!(serde_json::from_str::<Decimal>("2.3").is_err());
  assert!(serde_json::from_str::<Decimal>(r#""0.00000000000000000000000000001""#).is_err());
}

#[test]
fn order_book_rejects_inexact_decimal_delta_before_mutation() {
  let mut book = L2BookState::new("BTC-USD");
  let snapshot: WsV1Envelope<WsOrderBookData> = serde_json::from_str(
    r#"{"type":"SNAPSHOT","data":{"t":"SNAPSHOT","m":"BTC-USD","b":[{"q":"2","p":"100","c":"2"}],"a":[]},"ts":100,"seq":1}"#,
  )
  .unwrap();
  book.apply_ws_v1_envelope(&snapshot).unwrap();
  assert_eq!(
    book.best_bid(),
    Some((Decimal::from(100_u32), Decimal::from(2_u32)))
  );

  let invalid: Result<WsV1Envelope<WsOrderBookData>, _> = serde_json::from_str(
    r#"{"type":"DELTA","data":{"t":"DELTA","m":"BTC-USD","b":[{"q":"-1.99999999999999999999999999999","p":"100","c":"0.00000000000000000000000000001"}],"a":[]},"ts":101,"seq":2}"#,
  );
  assert!(invalid.is_err());
  assert_eq!(
    book.best_bid(),
    Some((Decimal::from(100_u32), Decimal::from(2_u32)))
  );
  assert_eq!(book.last_seq(), Some(1));

  let deletion: WsV1Envelope<WsOrderBookData> = serde_json::from_str(
    r#"{"type":"DELTA","data":{"t":"DELTA","m":"BTC-USD","b":[{"q":"-2","p":"100","c":"0"}],"a":[]},"ts":102,"seq":2}"#,
  )
  .unwrap();
  book.apply_ws_v1_envelope(&deletion).unwrap();
  assert_eq!(book.best_bid(), None);
  assert_eq!(book.last_seq(), Some(2));
}
