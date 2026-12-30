//! Offline deterministic unit tests for `xtencurl-proto`.

use crate::{
  DEFAULT_RATE_LIMIT_PER_MIN, DEFAULT_USER_AGENT, ExtendedRateLimiter, HttpMethod,
  MAINNET_EIP712_DOMAIN, MAINNET_REST_URL, MAINNET_STARKNET_CHAIN_ID, MAINNET_WS_V2_RPC_URL,
  Network, NonceGenerator, ORDER_EXPIRATION_BUFFER_SECS, RFQ_ORDER_RATE_LIMIT_PER_MIN,
  RateLimitBucket, RateLimitBudget, RateLimitConfig, RateLimitTier, SNIP12_DOMAIN_NAME,
  SNIP12_DOMAIN_REVISION, SNIP12_DOMAIN_VERSION, TESTNET_EIP712_DOMAIN, TESTNET_REST_URL,
  TESTNET_STARKNET_CHAIN_ID, TESTNET_WS_V2_RPC_URL, TRANSFER_EXPIRATION_BUFFER_SECS,
  WITHDRAWAL_EXPIRATION_BUFFER_SECS, WITHDRAWAL_MIN_EXPIRATION_SECS, is_valid_withdrawal_expiry,
  order_settlement_expiry_secs, transfer_settlement_expiry_secs, withdrawal_settlement_expiry_secs,
};
use xtencurl_types::ids::{MAX_SAFE_NONCE, Nonce, TimestampMs, TimestampSec};

#[test]
fn network_constants_and_domains() {
  assert_eq!(Network::Mainnet.rest_base_url(), MAINNET_REST_URL);
  assert_eq!(Network::Testnet.rest_base_url(), TESTNET_REST_URL);
  assert_eq!(Network::Mainnet.ws_v2_rpc_url(), MAINNET_WS_V2_RPC_URL);
  assert_eq!(Network::Testnet.ws_v2_rpc_url(), TESTNET_WS_V2_RPC_URL);
  assert_eq!(
    Network::Mainnet.eip712_signing_domain(),
    MAINNET_EIP712_DOMAIN
  );
  assert_eq!(
    Network::Testnet.eip712_signing_domain(),
    TESTNET_EIP712_DOMAIN
  );

  let main_domain = Network::Mainnet.starknet_domain();
  assert_eq!(main_domain.name(), SNIP12_DOMAIN_NAME);
  assert_eq!(main_domain.version(), SNIP12_DOMAIN_VERSION);
  assert_eq!(main_domain.chain_id(), MAINNET_STARKNET_CHAIN_ID);
  assert_eq!(main_domain.revision(), SNIP12_DOMAIN_REVISION);

  assert_eq!(
    Network::Testnet.starknet_domain().chain_id(),
    TESTNET_STARKNET_CHAIN_ID
  );
  assert!(!DEFAULT_USER_AGENT.is_empty());
  assert_eq!(HttpMethod::Patch.as_str(), "PATCH");
  assert_eq!(HttpMethod::Delete.as_str(), "DELETE");
}

#[test]
fn nonce_generator_and_expiration_buffers() {
  let mut nonces = NonceGenerator::new();
  assert_eq!(nonces.next_nonce(), Nonce::try_new(1).unwrap());
  assert_eq!(nonces.next_nonce(), Nonce::try_new(2).unwrap());

  // Wraps from MAX_SAFE_NONCE back to 1 (never 0).
  let mut wrap = NonceGenerator::starting_at(Nonce::try_new(MAX_SAFE_NONCE).unwrap());
  assert_eq!(wrap.next_nonce(), Nonce::try_new(MAX_SAFE_NONCE).unwrap());
  assert_eq!(wrap.next_nonce(), Nonce::try_new(1).unwrap());

  // Unchecked out-of-range initial value falls back safely to 1.
  let mut fallback = NonceGenerator::starting_at(Nonce::new(0));
  assert_eq!(fallback.next_nonce(), Nonce::try_new(1).unwrap());

  // Order expiry rounds ms upward to whole seconds + 14 days.
  assert_eq!(
    order_settlement_expiry_secs(TimestampMs::new(1_700_000_000_000)),
    Some(TimestampSec::new(
      1_700_000_000 + ORDER_EXPIRATION_BUFFER_SECS
    ))
  );
  assert_eq!(
    order_settlement_expiry_secs(TimestampMs::new(1_700_000_000_001)),
    Some(TimestampSec::new(
      1_700_000_001 + ORDER_EXPIRATION_BUFFER_SECS
    ))
  );
  assert_eq!(order_settlement_expiry_secs(TimestampMs::new(-1)), None);

  let now = TimestampSec::new(1_700_000_000);
  let wd_exp = withdrawal_settlement_expiry_secs(now).unwrap();
  assert_eq!(
    wd_exp.as_secs(),
    now.as_secs() + WITHDRAWAL_EXPIRATION_BUFFER_SECS
  );
  assert!(is_valid_withdrawal_expiry(now, wd_exp));
  assert!(!is_valid_withdrawal_expiry(
    now,
    TimestampSec::new(now.as_secs() + WITHDRAWAL_MIN_EXPIRATION_SECS - 1)
  ));

  let tr_exp = transfer_settlement_expiry_secs(now).unwrap();
  assert_eq!(
    tr_exp.as_secs(),
    now.as_secs() + TRANSFER_EXPIRATION_BUFFER_SECS
  );
}

#[test]
fn rate_limiter_tracks_general_and_rfq_buckets_atomically() {
  assert_eq!(
    RateLimitTier::Standard.requests_per_minute(),
    DEFAULT_RATE_LIMIT_PER_MIN
  );
  assert_eq!(RateLimitTier::Tier1.requests_per_minute(), 4_000);
  assert_eq!(RateLimitTier::Tier2.requests_per_minute(), 8_000);
  assert_eq!(RateLimitTier::Tier3.requests_per_minute(), 12_000);
  assert_eq!(
    RateLimitConfig::rfq_order_default().max_weight(),
    RFQ_ORDER_RATE_LIMIT_PER_MIN
  );

  let mut budget = RateLimitBudget::new(RateLimitConfig::new(2, 1_000), 10_000);
  assert_eq!(budget.available(10_000), 2);
  assert_eq!(budget.try_acquire(2, 10_000), Ok(()));
  assert_eq!(budget.try_acquire(1, 10_000), Err(500));
  assert_eq!(budget.try_acquire(1, 10_500), Ok(()));

  budget.record_rate_limited(10_500, 2_000);
  assert_eq!(budget.cooldown_remaining_ms(11_000), 1_500);
  assert_eq!(budget.try_acquire(1, 11_000), Err(1_500));

  // Dual limiter: exhausting RFQ bucket must NOT debit general bucket on rejected RFQ attempt.
  let mut dual = ExtendedRateLimiter::new(
    RateLimitConfig::new(10, 60_000),
    RateLimitConfig::new(1, 60_000),
    0,
  );
  assert_eq!(dual.try_acquire(RateLimitBucket::RfqOrder, 1, 0), Ok(()));
  assert!(dual.try_acquire(RateLimitBucket::RfqOrder, 1, 0).is_err());
  // General bucket still has 9 remaining (10 - 1 from the succeeded RFQ call).
  assert_eq!(dual.try_acquire(RateLimitBucket::General, 9, 0), Ok(()));
  assert!(dual.try_acquire(RateLimitBucket::General, 1, 0).is_err());
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::str::FromStr;
  use std::format;

  use crate::{
    ApiKey, ApiKeySource, EndpointOptions, EndpointUrlError, EndpointUrlField, Endpoints, Network,
    OrderSettlementInput,
    error::EncodeError,
    http::body::QueryBuilder,
    ws::{
      L2BookError, L2BookState, WsSessionConfig, WsV1Session, WsV1State, WsV2RpcSession, WsV2State,
    },
  };
  use xtencurl_types::{
    AccountId, CandleInterval, CandleType, Decimal, MarketName, Nonce, Side, TimestampMs, VaultId,
    WsV2BookDepth,
    ws::{
      v1::{WsV1CandlesStream, WsV1OrderbooksStream, WsV1Stream},
      v2::{
        WsV2AccountSelector, WsV2AccountSubscribeParams, WsV2OrderbooksSelector,
        WsV2SubscribeParams,
      },
    },
  };

  #[test]
  fn endpoints_validation_and_urls() {
    let main = Endpoints::official(Network::Mainnet);
    assert_eq!(
      main.join_rest_url("/api/v1/info/markets"),
      "https://api.starknet.extended.exchange/api/v1/info/markets"
    );
    let stream = WsV1Stream::Candles(WsV1CandlesStream::new(
      MarketName::from("BTC-USD"),
      CandleType::MarkPrices,
      CandleInterval::Pt1m,
    ));
    assert_eq!(
      main.ws_v1_url(&stream),
      "wss://api.starknet.extended.exchange/stream.extended.exchange/v1/candles/BTC-USD/mark-prices?interval=PT1M"
    );

    let custom = EndpointOptions::official(Network::Testnet)
      .with_rest_base_url("http://127.0.0.1:8080/")
      .with_ws_host_url("ws://127.0.0.1:8081/")
      .with_ws_v2_rpc_url("ws://127.0.0.1:8081/v2/rpc")
      .with_user_agent("my-trading-bot/1.0")
      .resolve()
      .unwrap();
    assert_eq!(custom.network(), Network::Testnet);
    assert_eq!(custom.rest_base_url(), "http://127.0.0.1:8080");
    assert_eq!(custom.ws_host_url(), "ws://127.0.0.1:8081");
    assert_eq!(custom.ws_v2_rpc_url(), "ws://127.0.0.1:8081/v2/rpc");
    assert_eq!(custom.rest_endpoint().as_str(), "http://127.0.0.1:8080");
    assert_eq!(custom.ws_host_endpoint().as_str(), "ws://127.0.0.1:8081");
    assert_eq!(
      custom.ws_v2_rpc_endpoint().as_str(),
      "ws://127.0.0.1:8081/v2/rpc"
    );
    assert_eq!(custom.user_agent(), "my-trading-bot/1.0");
    assert_eq!(
      Endpoints::default(),
      EndpointOptions::default().resolve().unwrap()
    );

    let empty_ua = EndpointOptions::default()
      .with_user_agent("   ")
      .resolve()
      .unwrap_err();
    assert_eq!(empty_ua.field(), EndpointUrlField::UserAgent);
    assert_eq!(empty_ua.reason(), EndpointUrlError::Empty);

    let ctrl_ua = EndpointOptions::default()
      .with_user_agent("bad\nagent")
      .resolve()
      .unwrap_err();
    assert_eq!(ctrl_ua.field(), EndpointUrlField::UserAgent);
    assert_eq!(ctrl_ua.reason(), EndpointUrlError::InvalidCharacters);

    let bad_scheme = EndpointOptions::default()
      .with_rest_base_url("ftp://example.com")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_scheme.field(), EndpointUrlField::RestBaseUrl);
    assert_eq!(bad_scheme.reason(), EndpointUrlError::UnsupportedScheme);

    let bad_ws_query = EndpointOptions::default()
      .with_ws_host_url("wss://example.com/ws?token=1")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_ws_query.field(), EndpointUrlField::WsHostUrl);
    assert_eq!(bad_ws_query.reason(), EndpointUrlError::QueryNotAllowed);
  }

  #[test]
  fn api_key_redaction_and_settlement_effective_fee() {
    let key = ApiKey::try_new("xten-secret-token-123").unwrap();
    assert_eq!(key.as_str(), "xten-secret-token-123");
    assert_eq!(key.api_key(), Some(&key));
    let dbg = format!("{key:?}");
    assert!(!dbg.contains("xten-secret-token-123"));
    assert!(dbg.contains("[REDACTED]"));
    assert!(ApiKey::try_new("").is_err());
    assert!(ApiKey::try_new("bad key").is_err());

    let input = OrderSettlementInput::new(
      Network::Mainnet,
      MarketName::from("BTC-USD"),
      Side::Buy,
      Decimal::from_str("0.5").unwrap(),
      Decimal::from_str("92000").unwrap(),
      Decimal::from_str("0.00025").unwrap(),
      TimestampMs::new(1_797_100_000_000),
      Nonce::try_new(77).unwrap(),
      VaultId::new(10_001),
    )
    .with_builder_fee(Decimal::from_str("0.00010").unwrap());
    assert_eq!(
      input.effective_fee_rate(),
      Some(Decimal::from_str("0.00035").unwrap())
    );
  }

  #[test]
  fn query_builder_percent_encodes_and_repeats() {
    let mut qb = QueryBuilder::new("/api/v1/info/markets");
    qb.push_many_str("market", ["BTC-USD", "ETH/USD"])
      .push_opt_str("cursor", Some("c1"))
      .push_opt_display("limit", Some(25u32))
      .push_many_display("id", [1u8, 2u8]);
    assert_eq!(
      qb.finish(),
      "/api/v1/info/markets?market=BTC-USD&market=ETH%2FUSD&cursor=c1&limit=25&id=1&id=2"
    );
  }

  #[test]
  fn ws_v1_and_v2_handshake_validation_and_replay() {
    let endpoints = Endpoints::official(Network::Mainnet);
    let key = ApiKey::try_new("secret-api-key").unwrap();

    // Private v1 /account requires X-Api-Key.
    let acct_v1 = WsV1Session::with_defaults(WsV1Stream::Account);
    assert!(matches!(
      acct_v1.handshake_request(&endpoints, None),
      Err(EncodeError::MissingApiKey)
    ));
    let hs = acct_v1.handshake_request(&endpoints, Some(&key)).unwrap();
    assert_eq!(
      hs.url(),
      "wss://api.starknet.extended.exchange/stream.extended.exchange/v1/account"
    );
    assert_eq!(hs.api_key(), Some("secret-api-key"));
    assert!(!format!("{hs:?}").contains("secret-api-key"));

    // Public v1 stream omits X-Api-Key and starts seq at 1.
    let mut pub_v1 = WsV1Session::new(
      WsV1Stream::Orderbooks(
        WsV1OrderbooksStream::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(1),
      ),
      WsSessionConfig::default().with_silence_timeout_ms(5_000),
    );
    assert_eq!(pub_v1.state(), WsV1State::Disconnected);
    pub_v1.on_connected(1_000);
    assert_eq!(pub_v1.state(), WsV1State::Connected);
    assert_eq!(pub_v1.expected_seq(), 1);
    assert_eq!(pub_v1.check_seq(1_100, 1), None);
    let gap = pub_v1.check_seq(1_200, 4).unwrap();
    assert_eq!(gap.expected(), 2);
    assert_eq!(gap.actual(), 4);
    assert_eq!(pub_v1.poll_timeout(), Some(6_200));
    assert!(!pub_v1.handle_timeout(6_199));
    assert!(pub_v1.handle_timeout(6_200));
    assert!(!pub_v1.handle_timeout(7_000));

    // WS v2 rejects invalid rfqOnly + depth=1 selector and replays desired topics on reconnect.
    let mut v2 = WsV2RpcSession::with_defaults(0);
    assert_eq!(v2.state(), WsV2State::Disconnected);
    let invalid_sel = WsV2OrderbooksSelector::new()
      .with_market(MarketName::from("AAPL-USD"))
      .with_depth(WsV2BookDepth::Top)
      .with_rfq_only(true);
    assert!(matches!(
      v2.subscribe(WsV2SubscribeParams::Orderbooks(invalid_sel)),
      Err(EncodeError::InvalidOrderBookSelector)
    ));

    let topic = v2
      .subscribe(WsV2SubscribeParams::Account(
        WsV2AccountSubscribeParams::new(
          WsV2AccountSelector::new(AccountId::new(42)),
          key.to_utf8_bytes(),
        ),
      ))
      .unwrap();
    assert_eq!(topic.as_str(), "account.42");
    assert_eq!(v2.desired_subscription_count(), 1);

    v2.on_connected(100);
    assert_eq!(v2.state(), WsV2State::Connected);
    assert_eq!(v2.expected_seq(), 0);
    let first_req = v2.poll_outbound(100).unwrap();
    assert_eq!(first_req.id().get(), 1);
    assert!(v2.poll_outbound(100).is_none());

    // Book starts uninitialized.
    let book = L2BookState::new("BTC-USD");
    assert!(!book.has_snapshot());
    assert_eq!(book.best_bid(), None);
    let _ = L2BookError::DeltaBeforeSnapshot;
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use core::str::FromStr;

  use crate::{
    ApiKey, DecodeError, EncodeError, Endpoints, HttpMethod, HttpOperation, Network,
    RateLimitBucket,
    http::{
      account::{GetBalance, GetOpenOrders, GetTradingFees, UpdateLeverage},
      builder::{GetBuilderDashboard, GetBuilderTrades},
      info::{
        GetAssetPrice, GetCandles, GetFundingHistory, GetMarkets, GetOpenInterests, GetOrderBook,
      },
      order::{
        CancelOrderByExternalId, CancelOrderById, MassCancelOrders, PlaceOrder, PlaceRfqOrder,
        SetDeadMansSwitch,
      },
      transfer::{CommitBridgeQuote, GetBridgeQuote},
    },
    ws::{
      L2BookError, L2BookState, WsSessionConfig, WsV1AccountEvent, WsV1Event, WsV1Session,
      WsV2Event, WsV2PushMessage, WsV2RpcSession, encode_ws_v2_request,
    },
  };
  use xtencurl_types::{
    BuilderId, CandleInterval, CandleType, Cursor, Decimal, Empty, ErrorCode, ExternalOrderId,
    MarketName, Nonce, OpenInterestInterval, OrderId, OrderType, SelfTradeProtectionLevel, Side,
    ThinVec, TimeInForce, TimestampMs, WsV2BookDepth,
    rest::{
      account::LeverageSetting,
      order::{MassCancelRequest, NewOrderRequest},
    },
    ws::{
      v1::{WsOrderBookData, WsV1OrderbooksStream, WsV1Stream},
      v2::{WsV2OrderbooksSelector, WsV2SubscribeParams},
    },
  };

  #[test]
  fn rest_operations_encode_and_decode_live_quirks() {
    let endpoints = Endpoints::official(Network::Mainnet);
    let key = ApiKey::try_new("test-key-999").unwrap();

    // Public GetMarkets with repeated market filter & pagination.
    let markets_op = GetMarkets::new()
      .with_markets(ThinVec::from_slice(&[
        MarketName::from("BTC-USD"),
        MarketName::from("ETH-USD"),
      ]))
      .with_limit(25);
    let req = markets_op.encode_request_for(&endpoints, None).unwrap();
    assert_eq!(req.method(), HttpMethod::Get);
    assert_eq!(
      req.path_and_query(),
      "/api/v1/info/markets?market=BTC-USD&market=ETH-USD&limit=25"
    );
    assert_eq!(req.api_key(), None);
    assert_eq!(req.user_agent(), endpoints.user_agent());

    // Public GetAssetPrice returns bare Decimal in data.
    let price_op = GetAssetPrice::new("XVS");
    let price_req = price_op.encode_request_for(&endpoints, None).unwrap();
    assert_eq!(price_req.path_and_query(), "/api/v1/info/assets/XVS/price");
    let price = price_op
      .decode_response(200, br#"{"status":"OK","data":"1.045"}"#)
      .unwrap();
    assert_eq!(price, Decimal::from_str("1.045").unwrap());

    // Public GetCandles, GetFundingHistory, GetOpenInterests.
    let candles_req = GetCandles::new(
      "BTC-USD",
      CandleType::MarkPrices,
      CandleInterval::Pt15m,
      100,
    )
    .with_end_time(TimestampMs::new(1_797_008_400_000))
    .encode_request()
    .unwrap();
    assert_eq!(
      candles_req.path_and_query(),
      "/api/v1/info/candles/BTC-USD/mark-prices?interval=PT15M&limit=100&endTime=1797008400000"
    );

    let funding_req =
      GetFundingHistory::new("BTC-USD", TimestampMs::new(1_000), TimestampMs::new(2_000))
        .with_cursor(Cursor::new(9))
        .with_limit(50)
        .encode_request()
        .unwrap();
    assert_eq!(
      funding_req.path_and_query(),
      "/api/v1/info/BTC-USD/funding?startTime=1000&endTime=2000&cursor=9&limit=50"
    );

    let oi_req = GetOpenInterests::new(
      "BTC-USD",
      OpenInterestInterval::Pt1h,
      TimestampMs::new(1_000),
      TimestampMs::new(2_000),
    )
    .encode_request()
    .unwrap();
    assert_eq!(
      oi_req.path_and_query(),
      "/api/v1/info/BTC-USD/open-interests?interval=PT1H&startTime=1000&endTime=2000"
    );

    // Public builder dashboard succeeds without an API key; private operations enforce X-Api-Key.
    let bd_req = GetBuilderDashboard
      .encode_request_for(&endpoints, None)
      .unwrap();
    assert_eq!(bd_req.path_and_query(), "/api/v1/info/builder/dashboard");
    assert_eq!(bd_req.api_key(), None);

    assert!(matches!(
      GetBalance.encode_request_for(&endpoints, None),
      Err(EncodeError::MissingApiKey)
    ));
    assert!(matches!(
      GetBuilderTrades::new().encode_request_for(&endpoints, None),
      Err(EncodeError::MissingApiKey)
    ));
    let bal_req = GetBalance
      .encode_request_for(&endpoints, Some(&key))
      .unwrap();
    assert_eq!(bal_req.api_key(), Some("test-key-999"));
    assert_eq!(bal_req.path_and_query(), "/api/v1/user/balance");

    // Quirk #9: HTTP 401 with 0-byte empty body -> DecodeError::HttpStatus (NOT Json error!).
    let unauth = GetBalance.decode_response(401, b"").unwrap_err();
    assert!(unauth.is_auth_error());
    assert!(
      matches!(unauth, DecodeError::HttpStatus(ref h) if h.status() == 401 && h.body().is_empty())
    );

    // Quirk #9: HTTP 403 HTML edge proxy rejection (missing User-Agent) -> HttpStatus.
    let forbidden = GetBalance
      .decode_response(403, b"<html><body>403 Forbidden</body></html>")
      .unwrap_err();
    assert!(forbidden.is_auth_error());
    assert!(matches!(forbidden, DecodeError::HttpStatus(ref h) if h.status() == 403));

    // Non-2xx JSON ApiError envelope -> structured EnvelopeError::Api.
    let rate_err = GetBalance
      .decode_response(
        429,
        br#"{"status":"ERROR","error":{"code":1950,"message":"System overloaded"}}"#,
      )
      .unwrap_err();
    assert!(rate_err.is_rate_limited());
    assert_eq!(rate_err.error_code(), Some(ErrorCode::SYSTEM_OVERLOADED));

    // Paginated builder trades and trading fees with builderId.
    let bt_req = GetBuilderTrades::new()
      .with_cursor(Cursor::new(777))
      .with_limit(1_000)
      .encode_request_for(&endpoints, Some(&key))
      .unwrap();
    assert_eq!(
      bt_req.path_and_query(),
      "/api/v1/builder/trades?cursor=777&limit=1000"
    );

    let fees_req = GetTradingFees::new()
      .with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")]))
      .with_builder_id(BuilderId::new(99))
      .encode_request_for(&endpoints, Some(&key))
      .unwrap();
    assert_eq!(
      fees_req.path_and_query(),
      "/api/v1/user/fees?market=BTC-USD&builderId=99"
    );

    let open_orders_req = GetOpenOrders::new()
      .with_order_type(OrderType::Limit)
      .with_side(Side::Buy)
      .encode_request_for(&endpoints, Some(&key))
      .unwrap();
    assert_eq!(
      open_orders_req.path_and_query(),
      "/api/v1/user/orders?type=LIMIT&side=BUY"
    );

    // Void mutations accept both empty 204 body and `{"status":"OK"}`.
    let lev_op = UpdateLeverage::new(LeverageSetting::new(
      MarketName::from("BTC-USD"),
      Decimal::from(10u32),
    ));
    let lev_req = lev_op.encode_request_for(&endpoints, Some(&key)).unwrap();
    assert_eq!(lev_req.method(), HttpMethod::Patch);
    assert_eq!(lev_req.content_type(), Some("application/json"));
    assert_eq!(
      lev_op.decode_response(200, br#"{"status":"OK"}"#).unwrap(),
      Empty
    );
    assert_eq!(lev_op.decode_response(204, b"").unwrap(), Empty);

    // CLOB vs RFQ order placement buckets & routes.
    let order_payload = NewOrderRequest::new(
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
    );
    let clob_req = PlaceOrder::new(order_payload.clone())
      .encode_request_for(&endpoints, Some(&key))
      .unwrap();
    assert_eq!(clob_req.path_and_query(), "/api/v1/user/order");
    assert_eq!(clob_req.rate_limit_bucket(), RateLimitBucket::General);

    let rfq_req = PlaceRfqOrder::new(order_payload)
      .encode_request_for(&endpoints, Some(&key))
      .unwrap();
    assert_eq!(rfq_req.path_and_query(), "/api/v1/user/order/rfq");
    assert_eq!(rfq_req.rate_limit_bucket(), RateLimitBucket::RfqOrder);

    // Mass cancel rejects empty filters locally (preventing error 1147).
    assert!(matches!(
      MassCancelOrders::new(MassCancelRequest::new()).encode_request_for(&endpoints, Some(&key)),
      Err(EncodeError::EmptyMassCancelFilter)
    ));
    let mc_req = MassCancelOrders::new(MassCancelRequest::new().with_cancel_all(true))
      .encode_request_for(&endpoints, Some(&key))
      .unwrap();
    assert_eq!(mc_req.path_and_query(), "/api/v1/user/order/massCancel");

    // Order cancel & DMS & bridge endpoints.
    assert_eq!(
      CancelOrderById::new(OrderId::new(12345))
        .encode_request_for(&endpoints, Some(&key))
        .unwrap()
        .path_and_query(),
      "/api/v1/user/order/12345"
    );
    assert_eq!(
      CancelOrderByExternalId::new("my/ext 1")
        .encode_request_for(&endpoints, Some(&key))
        .unwrap()
        .path_and_query(),
      "/api/v1/user/order?externalId=my%2Fext%201"
    );
    assert_eq!(
      SetDeadMansSwitch::disable()
        .encode_request_for(&endpoints, Some(&key))
        .unwrap()
        .path_and_query(),
      "/api/v1/user/deadmanswitch?countdownTime=0"
    );
    assert_eq!(
      GetBridgeQuote::new("ARC", "ARB", Decimal::from(500u32))
        .encode_request_for(&endpoints, Some(&key))
        .unwrap()
        .path_and_query(),
      "/api/v1/user/bridge/quote?chainIn=ARC&chainOut=ARB&amount=500"
    );
    assert_eq!(
      CommitBridgeQuote::new("q-1")
        .encode_request_for(&endpoints, Some(&key))
        .unwrap()
        .path_and_query(),
      "/api/v1/user/bridge/quote?id=q-1"
    );
  }

  #[test]
  fn l2_book_applies_rest_snapshot_ws_cumulative_and_additive_deltas() {
    let mut book = L2BookState::new("BTC-USD");

    // Delta before snapshot must fail.
    let early_delta: xtencurl_types::ws::v1::WsV1Envelope<WsOrderBookData> = serde_json::from_str(
      r#"{"type":"DELTA","data":{"t":"DELTA","m":"BTC-USD","b":[{"q":"1.0","p":"92400.0"}],"a":[]},"ts":1000,"seq":1}"#,
    )
    .unwrap();
    assert_eq!(
      book.apply_ws_v1_envelope(&early_delta),
      Err(L2BookError::DeltaBeforeSnapshot)
    );

    // Seed from REST snapshot.
    let rest_ob = GetOrderBook::new("BTC-USD")
      .decode_response(
        200,
        br#"{"status":"OK","data":{"market":"BTC-USD","bid":[{"qty":"2.0","price":"92400.0"},{"qty":"1.0","price":"92399.0"}],"ask":[{"qty":"1.5","price":"92401.0"}]}}"#,
      )
      .unwrap();
    book.apply_rest_snapshot(&rest_ob).unwrap();
    assert!(book.has_snapshot());
    assert_eq!(
      book.best_bid(),
      Some((
        Decimal::from_str("92400.0").unwrap(),
        Decimal::from_str("2.0").unwrap()
      ))
    );
    assert_eq!(
      book.best_ask(),
      Some((
        Decimal::from_str("92401.0").unwrap(),
        Decimal::from_str("1.5").unwrap()
      ))
    );
    assert_eq!(
      book.mid_price(),
      Some(Decimal::from_str("92400.5").unwrap())
    );
    assert_eq!(book.spread(), Some(Decimal::from_str("1.0").unwrap()));

    // Apply delta with explicit `c` (cumulative absolute qty) and additive `q` deletion (`-1.5`).
    let delta_env: xtencurl_types::ws::v1::WsV1Envelope<WsOrderBookData> = serde_json::from_str(
      r#"{
        "type": "DELTA",
        "data": {
          "t": "DELTA",
          "m": "BTC-USD",
          "b": [
            { "q": "0.5", "p": "92400.0", "c": "2.5" },
            { "q": "-1.0", "p": "92399.0", "c": "0" }
          ],
          "a": [
            { "q": "-1.5", "p": "92401.0" },
            { "q": "3.0", "p": "92402.0" }
          ]
        },
        "ts": 1797008400500,
        "seq": 2
      }"#,
    )
    .unwrap();
    book.apply_ws_v1_envelope(&delta_env).unwrap();
    assert_eq!(book.bid_len(), 1);
    assert_eq!(
      book.best_bid(),
      Some((
        Decimal::from_str("92400.0").unwrap(),
        Decimal::from_str("2.5").unwrap()
      ))
    );
    assert_eq!(book.ask_len(), 1);
    assert_eq!(
      book.best_ask(),
      Some((
        Decimal::from_str("92402.0").unwrap(),
        Decimal::from_str("3.0").unwrap()
      ))
    );
    assert_eq!(book.last_seq(), Some(2));

    // Market mismatch rejected without mutating book.
    let wrong_market: xtencurl_types::ws::v1::WsV1Envelope<WsOrderBookData> = serde_json::from_str(
      r#"{"type":"SNAPSHOT","data":{"t":"SNAPSHOT","m":"ETH-USD","b":[],"a":[]},"ts":2000,"seq":3}"#,
    )
    .unwrap();
    assert!(matches!(
      book.apply_ws_v1_envelope(&wrong_market),
      Err(L2BookError::MarketMismatch(_))
    ));
    assert_eq!(book.last_seq(), Some(2));
  }

  #[test]
  fn ws_v1_session_decodes_orderbook_and_account_frames() {
    let mut ob_session = WsV1Session::with_defaults(WsV1Stream::Orderbooks(
      WsV1OrderbooksStream::new()
        .with_market(MarketName::from("BTC-USD"))
        .with_depth(1),
    ));
    ob_session.on_connected(1_000);
    let events = ob_session
      .on_text_frame::<WsOrderBookData>(
        1_100,
        r#"{"type":"SNAPSHOT","data":{"t":"SNAPSHOT","m":"BTC-USD","b":[{"q":"1.2","p":"92400.0"}],"a":[{"q":"0.8","p":"92401.0"}],"d":"1"},"ts":1797008400100,"seq":1}"#,
      )
      .unwrap();
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], WsV1Event::Message(_)));

    let mut acct_session = WsV1Session::with_defaults(WsV1Stream::Account);
    acct_session.on_connected(2_000);
    let acct_events = acct_session
      .on_account_frame(
        2_100,
        r#"{"type":"DEPOSIT","data":{"id":"dep-1","accountId":42,"asset":"USD","amount":"500.0","status":"PROCESSED","timestamp":1797008400500},"ts":1797008400501,"seq":1}"#,
      )
      .unwrap();
    assert_eq!(acct_events.len(), 1);
    assert!(matches!(acct_events[0], WsV1AccountEvent::Message(_)));
  }

  #[test]
  fn ws_v2_rpc_session_end_to_end_string_id_ack_seq_zero_and_ping_rtt() {
    let mut session = WsV2RpcSession::new(
      WsSessionConfig::default()
        .with_client_ping_interval_ms(10_000)
        .with_client_ping_timeout_ms(5_000)
        .with_silence_timeout_ms(30_000),
      0,
    );
    let topic = session
      .subscribe(WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(WsV2BookDepth::Top),
      ))
      .unwrap();
    assert_eq!(topic.as_str(), "orderbooks.1.BTC-USD");

    session.on_connected(1_000);
    let sub_req = session.poll_outbound(1_000).unwrap();
    let sub_wire = encode_ws_v2_request(&sub_req).unwrap();
    assert!(sub_wire.contains(r#""id":1"#));
    assert!(sub_wire.contains(r#""method":"subscribe""#));

    // Quirk #12: server echoes stringified "id": "1".
    let ack_events = session
      .on_text_frame(
        1_050,
        r#"{"id":"1","result":{"method":"subscribe","status":"OK","subscription":"orderbooks.1.BTC-USD"},"jsonrpc":"2.0"}"#,
      )
      .unwrap();
    assert_eq!(ack_events.len(), 1);
    assert!(
      matches!(&ack_events[0], WsV2Event::Subscribed(t) if t.as_str() == "orderbooks.1.BTC-USD")
    );
    assert!(session.is_confirmed("orderbooks.1.BTC-USD"));

    // Push with seq: 0 (WS v2 starts at 0) -> no sequence gap, applies cleanly to L2BookState.
    let push_events = session
      .on_text_frame(
        1_100,
        r#"{"type":"ORDERBOOKS.SNAPSHOT","data":{"m":"BTC-USD","b":[{"q":"1.0","p":"92400.0"}],"a":[{"q":"2.0","p":"92401.0"}]},"error":null,"ts":1797008400600,"seq":0,"subscription":"orderbooks.1.BTC-USD"}"#,
      )
      .unwrap();
    assert_eq!(push_events.len(), 1);
    let mut book = L2BookState::new("BTC-USD");
    if let WsV2Event::Push(ref push) = push_events[0]
      && let WsV2PushMessage::OrderbookSnapshot(ref env) = **push
    {
      book.apply_ws_v2_push(env).unwrap();
    } else {
      panic!("expected OrderbookSnapshot push");
    }
    assert_eq!(
      book.best_bid().unwrap().0,
      Decimal::from_str("92400.0").unwrap()
    );

    // Bare-object FUNDING_RATES push with seq: 1 normalizes to 1-element ThinVec.
    let funding_events = session
      .on_text_frame(
        1_200,
        r#"{"type":"FUNDING_RATES","data":{"m":"BTC-USD","f":"0.0000125","T":1797008400000},"ts":1797008400700,"seq":1,"subscription":"funding-rates.BTC-USD"}"#,
      )
      .unwrap();
    assert_eq!(funding_events.len(), 1);
    assert!(matches!(
      &funding_events[0],
      WsV2Event::Push(p) if matches!(&**p, WsV2PushMessage::FundingRates(env) if env.data().unwrap().len() == 1)
    ));

    // Seq jump from 2 -> 5 produces SequenceGap + Push.
    let gap_events = session
      .on_text_frame(
        1_300,
        r#"{"type":"PRICES.MARK","data":{"m":"BTC-USD","p":"92400.5","ts":1797008400800},"ts":1797008400801,"seq":5,"subscription":"prices.mark.BTC-USD"}"#,
      )
      .unwrap();
    assert_eq!(gap_events.len(), 2);
    assert!(
      matches!(gap_events[0], WsV2Event::SequenceGap(g) if g.expected() == 2 && g.actual() == 5)
    );

    // Periodic client ping RPC & RTT measurement.
    assert!(session.handle_timeout(11_000).is_empty());
    let ping_req = session.poll_outbound(11_000).unwrap();
    assert_eq!(ping_req.id().get(), 2);
    let pong_events = session
      .on_text_frame(
        11_042,
        r#"{"id":"2","result":{"method":"ping","status":"OK"},"jsonrpc":"2.0"}"#,
      )
      .unwrap();
    assert_eq!(pong_events.len(), 1);
    assert!(matches!(pong_events[0], WsV2Event::Pong(42)));

    // list-subscriptions correlation.
    let list_id = session.request_list_subscriptions().unwrap();
    assert_eq!(list_id.get(), 3);
    let _ = session.poll_outbound(11_050).unwrap();
    let list_events = session
      .on_text_frame(
        11_060,
        r#"{"id":"3","result":{"method":"list-subscriptions","status":"OK","subscriptions":["orderbooks.1.BTC-USD"]},"jsonrpc":"2.0"}"#,
      )
      .unwrap();
    assert!(matches!(
      &list_events[0],
      WsV2Event::SubscriptionsListed(list) if list.len() == 1 && list[0].as_str() == "orderbooks.1.BTC-USD"
    ));

    // Unsubscribe updates confirmed set and emits Unsubscribed.
    assert!(session.unsubscribe("orderbooks.1.BTC-USD"));
    let unsub_req = session.poll_outbound(11_100).unwrap();
    assert_eq!(unsub_req.id().get(), 4);
    let unsub_events = session
      .on_text_frame(
        11_120,
        r#"{"id":"4","result":{"method":"unsubscribe","status":"OK","subscription":"orderbooks.1.BTC-USD"},"jsonrpc":"2.0"}"#,
      )
      .unwrap();
    assert!(
      matches!(&unsub_events[0], WsV2Event::Unsubscribed(t) if t.as_str() == "orderbooks.1.BTC-USD")
    );
    assert!(!session.is_confirmed("orderbooks.1.BTC-USD"));
  }

  #[test]
  fn config_structs_reject_unknown_fields() {
    let ep_ok: crate::EndpointOptions = serde_json::from_str(r#"{"network":"mainnet"}"#).unwrap();
    assert_eq!(ep_ok, crate::EndpointOptions::default());
    assert!(
      serde_json::from_str::<crate::EndpointOptions>(
        r#"{"network":"mainnet","unknownField":true}"#
      )
      .is_err()
    );

    let rl_ok: crate::RateLimitConfig =
      serde_json::from_str(r#"{"maxWeight":1000,"windowMs":60000}"#).unwrap();
    assert_eq!(rl_ok, crate::RateLimitConfig::default());
    assert!(
      serde_json::from_str::<crate::RateLimitConfig>(
        r#"{"maxWeight":1000,"windowMs":60000,"unknownField":true}"#
      )
      .is_err()
    );

    let ws_json = serde_json::to_string(&WsSessionConfig::default()).unwrap();
    assert_eq!(
      serde_json::from_str::<WsSessionConfig>(&ws_json).unwrap(),
      WsSessionConfig::default()
    );
    assert!(
      serde_json::from_str::<WsSessionConfig>(
        r#"{"clientPingIntervalMs":15000,"clientPingTimeoutMs":10000,"silenceTimeoutMs":35000,"outboundMaxPerMin":120,"maxSubscriptions":256,"unknownField":true}"#
      )
      .is_err()
    );
  }
}
