#![cfg(all(
  feature = "std",
  feature = "ureq",
  feature = "tungstenite",
  feature = "serde"
))]

//! Live wire verification against Extended Mainnet and Testnet under `strict-serde`.
//!
//! All tests in this suite are `#[ignore]` so offline `cargo test` stays deterministic and fast.
//!
//! - **Tier 0** (`tier0_*`): Zero-secret public REST, WebSocket v1, and WebSocket v2 RPC checks.
//!   Select network via `XTENCURL_LIVE_ENV=mainnet` or `XTENCURL_LIVE_ENV=testnet` (default: `testnet`).
//! - **Tier 1** (`tier1_*`): Authenticated Testnet private REST reads, private WS v1 `/account`,
//!   and zero-side-effect mutations (`MassCancelOrders`, `SetDeadMansSwitch::disable`) using
//!   `XTENCURL_TESTNET_API_KEY`.
//! - **Tier 2** (`tier2_*`): Optional end-to-end signed far-from-market Post-Only `PlaceOrder` ->
//!   `GetOrdersByExternalId` / `GetOpenOrders` -> `CancelOrderByExternalId` lifecycle using a
//!   short-lived signed payload in `XTENCURL_TESTNET_SIGNED_ORDER_JSON`.

use std::{
  env,
  time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use xtencurl::{
  http::{HttpClientError, UreqHttpClient},
  proto::{
    ApiKey, DecodeError, DefaultJsonCodec, EndpointOptions, HttpOperation, JsonCodec, Network,
    http::{
      account::{
        GetAccountInfo, GetAccountTrades, GetAccounts, GetAssetOperations, GetBalance, GetLeverage,
        GetOpenOrders, GetOrdersByExternalId, GetOrdersHistory, GetPositions, GetPositionsHistory,
        GetRebatesStats, GetSpotBalances, GetTradingFees, GetUserFundingHistory,
      },
      info::{
        GetAssetPrice, GetAssets, GetCandles, GetExchangeSettings, GetFundingHistory,
        GetInterestRateCurves, GetLatestInterestRateCurves, GetMarketStats, GetMarkets,
        GetMarketsStats, GetOpenInterests, GetOrderBook, GetPublicTrades, GetStarknetConfig,
        GetSystemStatus, GetVaultPerformance, GetVaultSummary,
      },
      order::{CancelOrderByExternalId, MassCancelOrders, PlaceOrder, SetDeadMansSwitch},
    },
    ws::{L2BookState, WsV1AccountEvent, WsV1Event, WsV2Event, WsV2PushMessage},
  },
  transport::HttpClientOptions,
  types::{
    CandleInterval, CandleType, EnvelopeError, MarketName, OpenInterestInterval, ThinVec,
    TimestampMs, Utf8Bytes, WsV2BookDepth,
    rest::order::{MassCancelRequest, NewOrderRequest},
    ws::{
      v1::{WsOrderBookData, WsPriceData, WsV1OrderbooksStream, WsV1Stream},
      v2::{WsV2OrderbooksSelector, WsV2SubscribeParams},
    },
  },
  ws::{TungsteniteWsV1Client, TungsteniteWsV2Client, WsClientError, WsClientOptions},
};

fn live_network() -> Network {
  match env::var("XTENCURL_LIVE_ENV")
    .unwrap_or_else(|_| "testnet".to_owned())
    .to_ascii_lowercase()
    .as_str()
  {
    "mainnet" => Network::Mainnet,
    "testnet" => Network::Testnet,
    other => panic!("unsupported XTENCURL_LIVE_ENV `{other}` (expected `testnet` or `mainnet`)"),
  }
}

fn http_client(network: Network) -> UreqHttpClient {
  UreqHttpClient::from_options(
    &EndpointOptions::official(network),
    &HttpClientOptions::new().with_timeout(Duration::from_secs(20)),
  )
  .expect("build ureq client")
}

fn now_ms() -> i64 {
  i64::try_from(
    SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock after unix epoch")
      .as_millis(),
  )
  .expect("epoch millis fits i64")
}

fn testnet_api_key() -> ApiKey {
  let raw = env::var("XTENCURL_TESTNET_API_KEY")
    .expect("XTENCURL_TESTNET_API_KEY must be set for Testnet private live tests");
  ApiKey::try_new(raw).expect("valid XTENCURL_TESTNET_API_KEY")
}

#[test]
#[ignore = "hits live Extended public REST endpoints"]
fn tier0_public_rest_strict_serde() {
  let network = live_network();
  let client = http_client(network);

  let status = client
    .execute(&GetSystemStatus)
    .expect("GetSystemStatus")
    .into_body();
  assert!(
    !status.status().is_empty(),
    "system operationalStatus must be non-empty"
  );

  let settings = client
    .execute(&GetExchangeSettings)
    .expect("GetExchangeSettings")
    .into_body();
  assert!(
    settings.starknet_contract_address().is_some()
      || settings.stark_ex_contract_address().is_some(),
    "expected contract address in GetExchangeSettings"
  );

  let starknet = client
    .execute(&GetStarknetConfig)
    .expect("GetStarknetConfig")
    .into_body();
  assert_eq!(starknet.name(), network.starknet_domain().name());
  assert_eq!(starknet.chain_id(), network.starknet_domain().chain_id());

  let all_markets = client
    .execute(&GetMarkets::new())
    .expect("GetMarkets (all)")
    .into_body();
  assert!(
    !all_markets.data().is_empty(),
    "expected at least one market on {network:?}"
  );

  let paged_markets = client
    .execute(&GetMarkets::new().with_limit(5))
    .expect("GetMarkets (paginated)")
    .into_body();
  assert!(!paged_markets.data().is_empty());

  let market = all_markets
    .data()
    .iter()
    .find(|m| m.name().as_str() == "BTC-USD")
    .or_else(|| {
      all_markets
        .data()
        .iter()
        .find(|m| m.is_perpetual() && m.active())
    })
    .expect("active perpetual market")
    .name()
    .clone();

  let stats_rows = client
    .execute(
      &GetMarketsStats::new().with_markets(ThinVec::from_slice(core::slice::from_ref(&market))),
    )
    .expect("GetMarketsStats")
    .into_body();
  assert!(
    !stats_rows.is_empty(),
    "expected stats row for {}",
    market.as_str()
  );

  let market_stats = client
    .execute(&GetMarketStats::new(market.clone()))
    .expect("GetMarketStats")
    .into_body();
  assert!(
    !market_stats.mark_price().is_zero(),
    "expected non-zero mark price for {}",
    market.as_str()
  );

  let orderbook = client
    .execute(&GetOrderBook::new(market.clone()))
    .expect("GetOrderBook")
    .into_body();
  assert_eq!(orderbook.market(), &market);

  let _trades = client
    .execute(&GetPublicTrades::new(market.clone()))
    .expect("GetPublicTrades")
    .into_body();

  let _trade_candles = client
    .execute(&GetCandles::new(
      market.clone(),
      CandleType::Trades,
      CandleInterval::Pt1h,
      5,
    ))
    .expect("GetCandles (trades)")
    .into_body();

  let mark_candles = client
    .execute(&GetCandles::new(
      market.clone(),
      CandleType::MarkPrices,
      CandleInterval::Pt1h,
      5,
    ))
    .expect("GetCandles (mark-prices)")
    .into_body();
  for candle in mark_candles.iter() {
    assert!(candle.volume().is_none(), "mark-prices candles omit volume");
  }

  let _index_candles = client
    .execute(&GetCandles::new(
      market.clone(),
      CandleType::IndexPrices,
      CandleInterval::Pt1h,
      5,
    ))
    .expect("GetCandles (index-prices)")
    .into_body();

  let end = now_ms();
  let start = end - 24 * 60 * 60 * 1_000;
  let _funding = client
    .execute(
      &GetFundingHistory::new(
        market.clone(),
        TimestampMs::new(start),
        TimestampMs::new(end),
      )
      .with_limit(5),
    )
    .expect("GetFundingHistory")
    .into_body();

  let _open_interest = client
    .execute(
      &GetOpenInterests::new(
        market.clone(),
        OpenInterestInterval::Pt1h,
        TimestampMs::new(start),
        TimestampMs::new(end),
      )
      .with_limit(5),
    )
    .expect("GetOpenInterests")
    .into_body();

  let assets = client
    .execute(&GetAssets::new())
    .expect("GetAssets")
    .into_body();
  assert!(
    !assets.is_empty(),
    "expected at least one asset on {network:?}"
  );

  let _usd_price = client
    .execute(&GetAssetPrice::new("USD"))
    .expect("GetAssetPrice")
    .into_body();

  let _vault_summary = client
    .execute(&GetVaultSummary)
    .expect("GetVaultSummary")
    .into_body();
  let _vault_perf = client
    .execute(&GetVaultPerformance::new().with_interval(Utf8Bytes::copy_from_str("WEEK")))
    .expect("GetVaultPerformance")
    .into_body();

  let _rate_curves = client
    .execute(&GetInterestRateCurves::new().with_interval(Utf8Bytes::copy_from_str("DAY")))
    .expect("GetInterestRateCurves")
    .into_body();
  let _latest_curves = client
    .execute(&GetLatestInterestRateCurves::new())
    .expect("GetLatestInterestRateCurves")
    .into_body();

  eprintln!(
    "tier0_public_rest_strict_serde ({network:?}): OK — {} markets, {} assets, primary={}",
    all_markets.data().len(),
    assets.len(),
    market.as_str()
  );
}

#[test]
#[ignore = "hits live Extended public WebSocket v1 streams"]
fn tier0_public_ws_v1_strict_serde() {
  let network = live_network();
  let options = WsClientOptions::official(network);

  // 1. Full L2 orderbook stream immediately sends an initial SNAPSHOT on both Mainnet and Testnet.
  let ob_stream =
    WsV1Stream::Orderbooks(WsV1OrderbooksStream::new().with_market(MarketName::from("BTC-USD")));
  let mut ob_client =
    TungsteniteWsV1Client::connect_default(ob_stream, &options).expect("connect WS v1 orderbooks");
  let ob_deadline = Instant::now() + Duration::from_secs(20);
  let mut book = L2BookState::new("BTC-USD");
  let mut got_ob = false;
  while Instant::now() < ob_deadline && !got_ob {
    let remaining = ob_deadline.saturating_duration_since(Instant::now());
    if let Some(events) = ob_client
      .next_events::<WsOrderBookData>(Some(remaining.min(Duration::from_secs(5))))
      .expect("read WS v1 orderbook frame")
    {
      for ev in events {
        if let WsV1Event::Message(env) = ev {
          assert_eq!(env.data().market().as_str(), "BTC-USD");
          assert!(env.seq() >= 1);
          book
            .apply_ws_v1_envelope(&env)
            .expect("apply WS v1 orderbook envelope");
          got_ob = true;
          break;
        }
      }
    }
  }
  assert!(
    got_ob,
    "expected at least one WS v1 orderbook frame on {network:?}"
  );
  let _ = ob_client.close();

  // 2. Mark price stream emits `MP` frames continuously on both Mainnet and Testnet.
  let mark_stream = WsV1Stream::MarkPrices(Some(MarketName::from("BTC-USD")));
  let mut mark_client = TungsteniteWsV1Client::connect_default(mark_stream, &options)
    .expect("connect WS v1 mark prices");
  let mark_deadline = Instant::now() + Duration::from_secs(20);
  let mut got_mark = false;
  while Instant::now() < mark_deadline && !got_mark {
    let remaining = mark_deadline.saturating_duration_since(Instant::now());
    if let Some(events) = mark_client
      .next_events::<WsPriceData>(Some(remaining.min(Duration::from_secs(5))))
      .expect("read WS v1 mark price frame")
    {
      for ev in events {
        if let WsV1Event::Message(env) = ev {
          assert_eq!(env.data().market().as_str(), "BTC-USD");
          assert!(!env.data().price().is_zero());
          assert!(env.seq() >= 1);
          got_mark = true;
          break;
        }
      }
    }
  }
  assert!(
    got_mark,
    "expected at least one WS v1 mark price frame on {network:?}"
  );
  let _ = mark_client.close();

  eprintln!("tier0_public_ws_v1_strict_serde ({network:?}): OK");
}

#[test]
#[ignore = "hits live Extended public WebSocket v2 RPC stream"]
fn tier0_public_ws_v2_strict_serde() {
  let network = live_network();
  let options = WsClientOptions::official(network);
  let mut client = TungsteniteWsV2Client::connect_default(&options).expect("connect WS v2 /v2/rpc");

  let _ = client.request_ping().expect("send WS v2 ping");
  let topic = client
    .subscribe(WsV2SubscribeParams::Orderbooks(
      WsV2OrderbooksSelector::new()
        .with_market(MarketName::from("BTC-USD"))
        .with_depth(WsV2BookDepth::Top),
    ))
    .expect("subscribe WS v2 orderbooks");
  assert_eq!(topic.as_str(), "orderbooks.1.BTC-USD");
  let _ = client
    .request_list_subscriptions()
    .expect("send WS v2 list-subscriptions");

  let mut saw_pong = false;
  let mut saw_subscribed = false;
  let mut saw_listed = false;
  let mut saw_push = false;
  let mut book = L2BookState::new("BTC-USD");

  let deadline = Instant::now() + Duration::from_secs(20);
  while Instant::now() < deadline && !(saw_pong && saw_subscribed && saw_listed && saw_push) {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if let Some(ev) = client
      .next_event(Some(remaining.min(Duration::from_secs(5))))
      .expect("read WS v2 event")
    {
      match ev {
        WsV2Event::Pong(_) => saw_pong = true,
        WsV2Event::Subscribed(t) => {
          assert_eq!(t.as_str(), topic.as_str());
          saw_subscribed = true;
        }
        WsV2Event::SubscriptionsListed(list) => {
          assert!(
            list.iter().any(|item| item.as_str() == topic.as_str()),
            "expected {} in list-subscriptions result",
            topic.as_str()
          );
          saw_listed = true;
        }
        WsV2Event::Push(push) => match &*push {
          WsV2PushMessage::OrderbookSnapshot(env) | WsV2PushMessage::OrderbookDelta(env) => {
            book
              .apply_ws_v2_push(env)
              .expect("apply WS v2 orderbook push");
            saw_push = true;
          }
          other => panic!("unexpected WS v2 push variant: {other:?}"),
        },
        WsV2Event::RpcError(err) => panic!("WS v2 RPC error: {err:?}"),
        WsV2Event::SequenceGap(gap) => panic!("WS v2 sequence gap: {gap:?}"),
        WsV2Event::PingTimeout => panic!("WS v2 ping timeout"),
        WsV2Event::SilenceTimeout => panic!("WS v2 silence timeout"),
        _ => {}
      }
    }
  }
  assert!(saw_pong, "expected WS v2 pong");
  assert!(saw_subscribed, "expected WS v2 subscribed ack");
  assert!(saw_listed, "expected WS v2 list-subscriptions result");
  assert!(saw_push, "expected WS v2 orderbook push");

  assert!(
    client
      .unsubscribe(topic.as_str())
      .expect("send WS v2 unsubscribe")
  );
  let unsub_deadline = Instant::now() + Duration::from_secs(15);
  let mut saw_unsubscribed = false;
  while Instant::now() < unsub_deadline && !saw_unsubscribed {
    let remaining = unsub_deadline.saturating_duration_since(Instant::now());
    if let Some(ev) = client
      .next_event(Some(remaining.min(Duration::from_secs(5))))
      .expect("read WS v2 unsubscribe event")
    {
      match ev {
        WsV2Event::Unsubscribed(t) => {
          assert_eq!(t.as_str(), topic.as_str());
          saw_unsubscribed = true;
        }
        WsV2Event::RpcError(err) => panic!("WS v2 unsubscribe RPC error: {err:?}"),
        _ => {}
      }
    }
  }
  assert!(saw_unsubscribed, "expected WS v2 unsubscribed ack");

  let _ = client.close();
  eprintln!("tier0_public_ws_v2_strict_serde ({network:?}): OK");
}

fn format_decode_error(err: &DecodeError) -> String {
  match err {
    DecodeError::Json(j) => format!("decode json: {j}"),
    DecodeError::Envelope(EnvelopeError::Api(api)) => {
      format!("api error {}: {}", api.code(), api.message())
    }
    DecodeError::Envelope(other) => format!("envelope error: {other}"),
    // Log only the numeric HTTP status code; never emit raw HTTP response body bytes.
    DecodeError::HttpStatus(h) => format!("HTTP status {}", h.status()),
    DecodeError::UnexpectedResponse(msg) => format!("unexpected response: {msg}"),
    other => format!("decode error: {other}"),
  }
}

fn format_http_error<E: std::fmt::Display>(err: &HttpClientError<E>) -> String {
  match err {
    HttpClientError::Decode(failed) => format!(
      "{} (HTTP {})",
      format_decode_error(failed.error()),
      failed.response().status_code()
    ),
    HttpClientError::Encode(e) => format!("encode error: {e}"),
    HttpClientError::Options(e) => format!("options error: {e}"),
    HttpClientError::EndpointConfig(e) => format!("endpoint config error: {e}"),
    HttpClientError::Transport(e) => format!("transport error: {e}"),
    other => format!("client error: {other}"),
  }
}

fn format_ws_error<E: std::fmt::Display>(err: &WsClientError<E>) -> String {
  match err {
    WsClientError::Decode(d) => format_decode_error(d),
    WsClientError::Encode(e) => format!("encode error: {e}"),
    WsClientError::Options(e) => format!("options error: {e}"),
    WsClientError::EndpointConfig(e) => format!("endpoint config error: {e}"),
    WsClientError::Transport(e) => format!("transport error: {e}"),
    WsClientError::Closed => String::from("WebSocket closed"),
    other => format!("WS client error: {other}"),
  }
}

fn check_http<Op: HttpOperation>(
  client: &UreqHttpClient,
  name: &str,
  op: &Op,
  passed: &mut usize,
  failures: &mut Vec<String>,
) -> Option<Op::Response> {
  match client.execute(op) {
    Ok(resp) => {
      *passed += 1;
      Some(resp.into_body())
    }
    Err(err) => {
      failures.push(format!("{name}: {}", format_http_error(&err)));
      None
    }
  }
}

fn check_http_allow_404<Op: HttpOperation>(
  client: &UreqHttpClient,
  name: &str,
  note_404: &str,
  op: &Op,
  passed: &mut usize,
  failures: &mut Vec<String>,
) {
  match client.execute(op) {
    Ok(_) => *passed += 1,
    Err(HttpClientError::Decode(ref failed)) if failed.response().status_code() == 404 => {
      eprintln!("{name}: HTTP 404 ({note_404})");
      *passed += 1;
    }
    Err(err) => failures.push(format!("{name}: {}", format_http_error(&err))),
  }
}

#[test]
#[ignore = "hits live Extended Testnet authenticated endpoints using XTENCURL_TESTNET_API_KEY"]
fn tier1_testnet_private_read_and_safe_write_strict_serde() {
  let api_key = testnet_api_key();
  let client = http_client(Network::Testnet).with_api_key(api_key.clone());

  let mut passed = 0usize;
  let mut failures: Vec<String> = Vec::new();

  let account = check_http(
    &client,
    "GetAccountInfo",
    &GetAccountInfo,
    &mut passed,
    &mut failures,
  );
  let accounts = check_http(
    &client,
    "GetAccounts",
    &GetAccounts,
    &mut passed,
    &mut failures,
  );
  if let (Some(acct), Some(list)) = (&account, &accounts)
    && !list.iter().any(|a| a.account_id() == acct.account_id())
  {
    failures.push(String::from(
      "GetAccounts: response did not include the current authenticated account",
    ));
  }

  // Extended returns HTTP 404 on `/user/balance` and `/user/spot/balances` when an account has
  // zero collateral and no spot balances.
  check_http_allow_404(
    &client,
    "GetBalance",
    "zero-balance/unfunded testnet account",
    &GetBalance,
    &mut passed,
    &mut failures,
  );
  check_http_allow_404(
    &client,
    "GetSpotBalances",
    "no collateral or spot balances on testnet account",
    &GetSpotBalances::new(),
    &mut passed,
    &mut failures,
  );

  let _ = check_http(
    &client,
    "GetPositions",
    &GetPositions::new(),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetPositionsHistory",
    &GetPositionsHistory::new().with_limit(10),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetOpenOrders",
    &GetOpenOrders::new(),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetOrdersHistory",
    &GetOrdersHistory::new().with_limit(10),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetAccountTrades",
    &GetAccountTrades::new().with_limit(10),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetUserFundingHistory",
    &GetUserFundingHistory::new().with_limit(10),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetTradingFees",
    &GetTradingFees::new().with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")])),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetLeverage",
    &GetLeverage::new().with_markets(ThinVec::from_slice(&[MarketName::from("BTC-USD")])),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetAssetOperations",
    &GetAssetOperations::new().with_limit(10),
    &mut passed,
    &mut failures,
  );

  check_http_allow_404(
    &client,
    "GetRebatesStats",
    "no rebates data on testnet account",
    &GetRebatesStats,
    &mut passed,
    &mut failures,
  );

  // Zero-side-effect authenticated writes (X-Api-Key only, no Stark signature required).
  let _ = check_http(
    &client,
    "MassCancelOrders (cancelAll)",
    &MassCancelOrders::new(MassCancelRequest::new().with_cancel_all(true)),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "SetDeadMansSwitch::disable",
    &SetDeadMansSwitch::disable(),
    &mut passed,
    &mut failures,
  );

  // Private WebSocket v1 `/account` authenticated handshake and strict-serde frame check.
  let ws_opts = WsClientOptions::testnet().with_api_key(api_key);
  let mut decoded_frames = 0usize;
  match TungsteniteWsV1Client::connect_default(WsV1Stream::Account, &ws_opts) {
    Ok(mut acct_ws) => {
      let ws_deadline = Instant::now() + Duration::from_secs(4);
      let mut ws_decode_errors = 0usize;
      let mut ws_failed = false;
      while Instant::now() < ws_deadline {
        let remaining = ws_deadline.saturating_duration_since(Instant::now());
        match acct_ws.next_account_events(Some(remaining.min(Duration::from_secs(2)))) {
          Ok(Some(events)) => {
            for ev in events {
              if let WsV1AccountEvent::Message(_) = ev {
                decoded_frames += 1;
              }
            }
          }
          Ok(None) => break,
          Err(err) => {
            failures.push(format!(
              "WS v1 /account (frame decode): {}",
              format_ws_error(&err)
            ));
            ws_failed = true;
            if matches!(err, WsClientError::Decode(_)) {
              ws_decode_errors += 1;
              if ws_decode_errors >= 10 {
                break;
              }
            } else {
              break;
            }
          }
        }
      }
      if !ws_failed {
        passed += 1;
      }
      let _ = acct_ws.close();
    }
    Err(err) => {
      failures.push(format!(
        "WS v1 /account (connect): {}",
        format_ws_error(&err)
      ));
    }
  }

  assert!(
    failures.is_empty(),
    "tier1_testnet_private_read_and_safe_write_strict_serde: {} check(s) failed ({passed} passed, ws_v1_frames={decoded_frames}):\n- {}",
    failures.len(),
    failures.join("\n- ")
  );

  let account_count = accounts.as_ref().map_or(0, ThinVec::len);
  eprintln!(
    "tier1_testnet_private_read_and_safe_write_strict_serde: OK (checks_passed={passed}, accounts={account_count}, ws_v1_frames={decoded_frames})"
  );
}

#[test]
#[ignore = "places and immediately cancels a signed far-from-market Testnet Post-Only order"]
fn tier2_testnet_signed_order_lifecycle_strict_serde() {
  let api_key = testnet_api_key();
  let order_json = env::var("XTENCURL_TESTNET_SIGNED_ORDER_JSON")
    .expect("XTENCURL_TESTNET_SIGNED_ORDER_JSON must be set by ci/mint_testnet_order.py");
  let order: NewOrderRequest = DefaultJsonCodec::default()
    .decode_slice(order_json.as_bytes())
    .expect("decode signed NewOrderRequest under strict-serde");
  assert!(
    order.post_only(),
    "Tier 2 live test order must always be post-only"
  );

  let client = http_client(Network::Testnet).with_api_key(api_key);
  let placed = client
    .execute(&PlaceOrder::new(order.clone()))
    .expect("PlaceOrder (signed far-from-market Post-Only)")
    .into_body();
  assert_eq!(placed.external_id(), order.id());

  // Always cancel the resting test order even if an intermediate read assertion fails.
  let verify_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    let by_ext = client
      .execute(&GetOrdersByExternalId::new(placed.external_id().clone()))
      .expect("GetOrdersByExternalId")
      .into_body();
    assert!(
      by_ext.iter().any(|o| o.id() == placed.id()),
      "expected placed order {} in GetOrdersByExternalId",
      placed.id()
    );
    let _open = client
      .execute(&GetOpenOrders::new())
      .expect("GetOpenOrders after PlaceOrder")
      .into_body();
  }));

  let cancel_res = client.execute(&CancelOrderByExternalId::new(placed.external_id().clone()));
  if cancel_res.is_err() {
    let _ = client.execute(&MassCancelOrders::new(
      MassCancelRequest::new().with_cancel_all(true),
    ));
  }
  cancel_res.expect("CancelOrderByExternalId");

  if let Err(payload) = verify_result {
    std::panic::resume_unwind(payload);
  }

  eprintln!(
    "tier2_testnet_signed_order_lifecycle_strict_serde: OK (placed & cancelled order_id={})",
    placed.id()
  );
}
