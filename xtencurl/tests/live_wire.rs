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
//! - **Tier 0** (`tier0_*`): Zero-secret public REST (`ureq` + `reqwest`), WebSocket v1
//!   (`tungstenite` + `tokio-tungstenite`), and WebSocket v2 RPC (`tungstenite` +
//!   `tokio-tungstenite`) checks. Select network via `XTENCURL_LIVE_ENV=mainnet` or
//!   `XTENCURL_LIVE_ENV=testnet` (default: `testnet`).
//! - **Tier 1** (`tier1_*`): Strictly read-only authenticated Testnet private REST reads (all 19
//!   private read operations) and private WS v1 `/account` using `XTENCURL_TESTNET_API_KEY`.
//! - **Tier 2** (`tier2_*`): Authenticated Testnet do-and-undo (`UpdateAccountInfo`,
//!   `UpdateLeverage`, `SetDeadMansSwitch`, resting far-from-price post-only `GTT` <= 10m orders
//!   cancelled via `CancelOrderByExternalId`, `CancelOrderById`, and `MassCancelOrders`), refused-
//!   on-purpose (`PlaceRfqOrder`, `CreateTransfer`, `CreateWithdrawal`, `CommitBridgeQuote` with
//!   ephemeral Stark keys and `0.01` USDC refusal amounts), and balance-gated (`>= 100 USDC`)
//!   pay-a-little smallest-size IOC open + reduce-only IOC close round-trip (`PlaceOrder`).

use std::{
  collections::BTreeSet,
  env,
  process::Command,
  thread,
  time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(feature = "reqwest")]
use xtencurl::ReqwestHttpClient;
#[cfg(feature = "tokio-tungstenite")]
use xtencurl::{TokioTungsteniteWsV1Client, TokioTungsteniteWsV2Client};
use xtencurl::{
  http::{HttpClientError, UreqHttpClient},
  proto::{
    ApiKey, DecodeError, DefaultJsonCodec, EndpointOptions, HttpOperation, JsonCodec, Network,
    http::{
      account::{
        GetAccountInfo, GetAccountTrades, GetAccounts, GetAssetOperations, GetBalance, GetLeverage,
        GetOpenOrders, GetOrderById, GetOrdersByExternalId, GetOrdersHistory, GetPositions,
        GetPositionsHistory, GetRebatesStats, GetSpotBalances, GetTradingFees,
        GetUserFundingHistory, UpdateAccountInfo, UpdateLeverage,
      },
      builder::{GetBuilderDashboard, GetBuilderTrades},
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
    ws::{L2BookState, WsV1AccountEvent, WsV1Event, WsV2Event, WsV2PushMessage},
  },
  transport::{HttpClientOptions, WsConnectOptions},
  types::{
    CandleInterval, CandleType, Decimal, EnvelopeError, ErrorCode, MarketName,
    OpenInterestInterval, OrderId, OrderStatus, PositionSide, ThinVec, TimeInForce, TimestampMs,
    Utf8Bytes, WsV2BookDepth, WsV2CandleType, WsV2PriceType,
    rest::{
      account::{LeverageSetting, UpdateAccountInfoRequest},
      info::{Candle, Market, PublicTrade},
      order::{MassCancelRequest, NewOrderRequest},
      transfer::{TransferRequest, WithdrawalRequest},
    },
    ws::{
      v1::{WsOrderBookData, WsPriceData, WsV1CandlesStream, WsV1OrderbooksStream, WsV1Stream},
      v2::{
        WsV2CandlesSelector, WsV2MarketSelector, WsV2OrderbooksSelector, WsV2PricesSelector,
        WsV2SubscribeParams,
      },
    },
  },
  ws::{TungsteniteWsV1Client, TungsteniteWsV2Client, WsClientError, WsClientOptions},
};

/// Published Extended REST rate limit (Default / Standard tier, throttled per IP address):
/// `1,000` requests per minute (`xtencurl_proto::rate_limit::DEFAULT_RATE_LIMIT_PER_MIN = 1_000`,
/// `DEFAULT_WINDOW_MS = 60_000`).
/// Source: https://api.docs.extended.exchange/#rate-limits
///
/// Half of the published limit is `500` requests per `60,000` ms (`120` ms per request).
/// Sleeping `125` ms after each request caps throughput at `480` requests/minute (`<= 48%` of
/// the published `1,000` req/min limit).
const PACE_MS_PER_REQUEST: u64 = 125;

fn pace() {
  thread::sleep(Duration::from_millis(PACE_MS_PER_REQUEST));
}

#[cfg(feature = "reqwest")]
async fn pace_async() {
  tokio::time::sleep(Duration::from_millis(PACE_MS_PER_REQUEST)).await;
}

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

fn live_http_options() -> HttpClientOptions {
  HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20))
}

fn http_client(network: Network) -> UreqHttpClient {
  UreqHttpClient::from_options(&EndpointOptions::official(network), &live_http_options())
    .expect("build ureq client")
}

fn live_ws_options(network: Network) -> WsClientOptions {
  WsClientOptions::official(network).with_connect_options(
    WsConnectOptions::new(network.ws_v2_rpc_url()).with_connect_timeout(Duration::from_secs(10)),
  )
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

/// Discovers a live active perpetual market symbol from `GetMarkets` (preferring `BTC-USD` if
/// listed and active, otherwise the first active perpetual market or first listed market).
fn pick_active_perp_market(client: &UreqHttpClient) -> MarketName {
  let all_markets = client
    .execute(&GetMarkets::new())
    .expect("GET /api/v1/info/markets failed")
    .into_body();
  pace();
  assert!(
    !all_markets.data().is_empty(),
    "GET /api/v1/info/markets returned empty market list"
  );
  all_markets
    .data()
    .iter()
    .find(|m| m.name().as_str() == "BTC-USD" && m.active())
    .or_else(|| {
      all_markets
        .data()
        .iter()
        .find(|m| m.is_perpetual() && m.active())
    })
    .or_else(|| all_markets.data().first())
    .expect("GET /api/v1/info/markets must contain at least one market")
    .name()
    .clone()
}

fn format_public_http_error<E: std::fmt::Display>(err: &HttpClientError<E>) -> String {
  if let HttpClientError::Decode(failed) = err {
    let body = String::from_utf8_lossy(failed.response().body());
    let snippet: String = body.chars().take(240).collect();
    format!(
      "{} (HTTP {}, body={snippet:?})",
      format_decode_error(failed.error()),
      failed.response().status_code()
    )
  } else {
    format_http_error(err)
  }
}

fn record_failure(failures: &mut Vec<String>, label: &str, err: impl std::fmt::Display) {
  let msg = format!("{label}: {err}");
  eprintln!("FAIL {msg}");
  failures.push(msg);
}

fn run_public_op<Op: HttpOperation>(
  client: &UreqHttpClient,
  op: &Op,
  label: &str,
  passed: &mut usize,
  failures: &mut Vec<String>,
) -> Option<Op::Response> {
  let res = client.execute(op);
  pace();
  match res {
    Ok(resp) => {
      *passed += 1;
      Some(resp.into_body())
    }
    Err(err) => {
      record_failure(failures, label, format_public_http_error(&err));
      None
    }
  }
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
  let mut passed = 0usize;
  let mut failures: Vec<String> = Vec::new();

  if let Some(status) = run_public_op(
    &client,
    &GetSystemStatus,
    "GetSystemStatus",
    &mut passed,
    &mut failures,
  ) && status.status().is_empty()
  {
    record_failure(
      &mut failures,
      "GetSystemStatus",
      "system operationalStatus must be non-empty",
    );
  }

  if let Some(settings) = run_public_op(
    &client,
    &GetExchangeSettings,
    "GetExchangeSettings",
    &mut passed,
    &mut failures,
  ) && settings.starknet_contract_address().is_none()
    && settings.stark_ex_contract_address().is_none()
  {
    record_failure(
      &mut failures,
      "GetExchangeSettings",
      "expected contract address in GetExchangeSettings",
    );
  }

  if let Some(starknet) = run_public_op(
    &client,
    &GetStarknetConfig,
    "GetStarknetConfig",
    &mut passed,
    &mut failures,
  ) {
    if starknet.name() != network.starknet_domain().name() {
      record_failure(
        &mut failures,
        "GetStarknetConfig",
        format!(
          "expected name {:?}, got {:?}",
          network.starknet_domain().name(),
          starknet.name()
        ),
      );
    }
    if starknet.chain_id() != network.starknet_domain().chain_id() {
      record_failure(
        &mut failures,
        "GetStarknetConfig",
        format!(
          "expected chain_id {:?}, got {:?}",
          network.starknet_domain().chain_id(),
          starknet.chain_id()
        ),
      );
    }
  }

  let all_markets = run_public_op(
    &client,
    &GetMarkets::new(),
    "GetMarkets (all)",
    &mut passed,
    &mut failures,
  );
  if let Some(ref page) = all_markets
    && page.data().is_empty()
  {
    record_failure(
      &mut failures,
      "GetMarkets (all)",
      format!("expected at least one market on {network:?}"),
    );
  }

  if let Some(paged_markets) = run_public_op(
    &client,
    &GetMarkets::new().with_limit(5),
    "GetMarkets (paginated)",
    &mut passed,
    &mut failures,
  ) && paged_markets.data().is_empty()
  {
    record_failure(
      &mut failures,
      "GetMarkets (paginated)",
      "returned empty market page",
    );
  }

  let active_market = all_markets.as_ref().and_then(|page| {
    page
      .data()
      .iter()
      .find(|m| m.name().as_str() == "BTC-USD" && m.active())
      .or_else(|| page.data().iter().find(|m| m.is_perpetual() && m.active()))
      .or_else(|| page.data().first())
      .map(|m| m.name().clone())
  });

  if let Some(all_stats) = run_public_op(
    &client,
    &GetMarketsStats::new(),
    "GetMarketsStats (all)",
    &mut passed,
    &mut failures,
  ) && all_stats.is_empty()
  {
    record_failure(
      &mut failures,
      "GetMarketsStats (all)",
      "returned empty stats list",
    );
  }

  let end = now_ms();
  let start = end - 24 * 60 * 60 * 1_000;

  if let Some(ref market) = active_market {
    if let Some(stats_rows) = run_public_op(
      &client,
      &GetMarketsStats::new().with_markets(ThinVec::from_slice(core::slice::from_ref(market))),
      "GetMarketsStats (filtered)",
      &mut passed,
      &mut failures,
    ) && stats_rows.is_empty()
    {
      record_failure(
        &mut failures,
        "GetMarketsStats (filtered)",
        format!("expected stats row for {}", market.as_str()),
      );
    }

    if let Some(market_stats) = run_public_op(
      &client,
      &GetMarketStats::new(market.clone()),
      "GetMarketStats",
      &mut passed,
      &mut failures,
    ) && market_stats.mark_price().is_zero()
    {
      record_failure(
        &mut failures,
        "GetMarketStats",
        format!("expected non-zero mark price for {}", market.as_str()),
      );
    }

    if let Some(orderbook) = run_public_op(
      &client,
      &GetOrderBook::new(market.clone()),
      "GetOrderBook",
      &mut passed,
      &mut failures,
    ) && orderbook.market() != market
    {
      record_failure(
        &mut failures,
        "GetOrderBook",
        format!(
          "expected market {}, got {}",
          market.as_str(),
          orderbook.market().as_str()
        ),
      );
    }

    let _ = run_public_op(
      &client,
      &GetPublicTrades::new(market.clone()),
      "GetPublicTrades",
      &mut passed,
      &mut failures,
    );

    let _ = run_public_op(
      &client,
      &GetCandles::new(market.clone(), CandleType::Trades, CandleInterval::Pt1h, 5),
      "GetCandles (trades)",
      &mut passed,
      &mut failures,
    );

    if let Some(mark_candles) = run_public_op(
      &client,
      &GetCandles::new(
        market.clone(),
        CandleType::MarkPrices,
        CandleInterval::Pt1h,
        5,
      ),
      "GetCandles (mark-prices)",
      &mut passed,
      &mut failures,
    ) {
      for candle in mark_candles.iter() {
        if candle.volume().is_some() {
          record_failure(
            &mut failures,
            "GetCandles (mark-prices)",
            "mark-prices candles should omit volume",
          );
          break;
        }
      }
    }

    let _ = run_public_op(
      &client,
      &GetCandles::new(
        market.clone(),
        CandleType::IndexPrices,
        CandleInterval::Pt1h,
        5,
      ),
      "GetCandles (index-prices)",
      &mut passed,
      &mut failures,
    );

    let _ = run_public_op(
      &client,
      &GetFundingHistory::new(
        market.clone(),
        TimestampMs::new(start),
        TimestampMs::new(end),
      )
      .with_limit(5),
      "GetFundingHistory",
      &mut passed,
      &mut failures,
    );

    let _ = run_public_op(
      &client,
      &GetOpenInterests::new(
        market.clone(),
        OpenInterestInterval::Pt1h,
        TimestampMs::new(start),
        TimestampMs::new(end),
      )
      .with_limit(5),
      "GetOpenInterests",
      &mut passed,
      &mut failures,
    );
  } else {
    record_failure(
      &mut failures,
      "market-scoped public reads",
      "skipped because GetMarkets returned no markets",
    );
  }

  let assets = run_public_op(
    &client,
    &GetAssets::new(),
    "GetAssets",
    &mut passed,
    &mut failures,
  );
  if let Some(ref list) = assets
    && list.is_empty()
  {
    record_failure(
      &mut failures,
      "GetAssets",
      format!("expected at least one asset on {network:?}"),
    );
  }

  let target_asset = assets.as_ref().and_then(|list| {
    list
      .iter()
      .find(|a| a.active() && a.is_vault_share() == Some(true))
      .or_else(|| list.iter().find(|a| a.active() && a.is_collateral()))
      .or_else(|| list.first())
      .map(|a| a.name().clone())
  });
  if let Some(asset_name) = target_asset {
    let _ = run_public_op(
      &client,
      &GetAssetPrice::new(asset_name),
      "GetAssetPrice",
      &mut passed,
      &mut failures,
    );
  } else {
    record_failure(
      &mut failures,
      "GetAssetPrice",
      "skipped because GetAssets returned no assets",
    );
  }

  let _ = run_public_op(
    &client,
    &GetVaultSummary,
    "GetVaultSummary",
    &mut passed,
    &mut failures,
  );
  let _ = run_public_op(
    &client,
    &GetVaultPerformance::new().with_interval(Utf8Bytes::copy_from_str("WEEK")),
    "GetVaultPerformance",
    &mut passed,
    &mut failures,
  );

  let _ = run_public_op(
    &client,
    &GetInterestRateCurves::new().with_interval(Utf8Bytes::copy_from_str("DAY")),
    "GetInterestRateCurves",
    &mut passed,
    &mut failures,
  );
  let _ = run_public_op(
    &client,
    &GetLatestInterestRateCurves::new(),
    "GetLatestInterestRateCurves",
    &mut passed,
    &mut failures,
  );

  if let Some(dashboard) = run_public_op(
    &client,
    &GetBuilderDashboard,
    "GetBuilderDashboard",
    &mut passed,
    &mut failures,
  ) {
    eprintln!(
      "GetBuilderDashboard ({network:?}): total={} day={} week={} month={} daily={}",
      dashboard.total().len(),
      dashboard.day().len(),
      dashboard.week().len(),
      dashboard.month().len(),
      dashboard.daily().len(),
    );
  }

  assert!(
    failures.is_empty(),
    "tier0_public_rest_strict_serde ({network:?}): {} failure(s) ({passed} passed):\n- {}",
    failures.len(),
    failures.join("\n- ")
  );

  eprintln!(
    "tier0_public_rest_strict_serde ({network:?}): OK — passed={passed}, markets={}, assets={}, primary={}",
    all_markets.as_ref().map_or(0, |m| m.data().len()),
    assets.as_ref().map_or(0, ThinVec::len),
    active_market.as_ref().map_or("<none>", MarketName::as_str),
  );
}

#[cfg(feature = "reqwest")]
#[tokio::test]
#[ignore = "hits live Extended public REST endpoints via reqwest"]
async fn tier0_public_rest_strict_serde_async() {
  let network = live_network();
  let client =
    ReqwestHttpClient::from_options(&EndpointOptions::official(network), &live_http_options())
      .expect("build reqwest client");
  let mut passed = 0usize;
  let mut failures: Vec<String> = Vec::new();

  match client.execute(&GetSystemStatus).await {
    Ok(resp) => {
      passed += 1;
      if resp.into_body().status().is_empty() {
        record_failure(
          &mut failures,
          "async GetSystemStatus",
          "empty operationalStatus",
        );
      }
    }
    Err(err) => record_failure(
      &mut failures,
      "async GetSystemStatus",
      format_public_http_error(&err),
    ),
  }
  pace_async().await;

  match client.execute(&GetStarknetConfig).await {
    Ok(resp) => {
      passed += 1;
      let cfg = resp.into_body();
      if cfg.chain_id() != network.starknet_domain().chain_id() {
        record_failure(
          &mut failures,
          "async GetStarknetConfig",
          format!(
            "expected chain_id {:?}, got {:?}",
            network.starknet_domain().chain_id(),
            cfg.chain_id()
          ),
        );
      }
    }
    Err(err) => record_failure(
      &mut failures,
      "async GetStarknetConfig",
      format_public_http_error(&err),
    ),
  }
  pace_async().await;

  match client.execute(&GetMarkets::new().with_limit(5)).await {
    Ok(resp) => {
      passed += 1;
      if resp.into_body().data().is_empty() {
        record_failure(
          &mut failures,
          "async GetMarkets",
          "returned empty market page",
        );
      }
    }
    Err(err) => record_failure(
      &mut failures,
      "async GetMarkets",
      format_public_http_error(&err),
    ),
  }
  pace_async().await;

  match client.execute(&GetBuilderDashboard).await {
    Ok(_) => passed += 1,
    Err(err) => record_failure(
      &mut failures,
      "async GetBuilderDashboard",
      format_public_http_error(&err),
    ),
  }
  pace_async().await;

  match client.execute(&GetVaultSummary).await {
    Ok(_) => passed += 1,
    Err(err) => record_failure(
      &mut failures,
      "async GetVaultSummary",
      format_public_http_error(&err),
    ),
  }

  assert!(
    failures.is_empty(),
    "tier0_public_rest_strict_serde_async ({network:?}): {} failure(s) ({passed} passed):\n- {}",
    failures.len(),
    failures.join("\n- ")
  );

  eprintln!("tier0_public_rest_strict_serde_async ({network:?}): OK — passed={passed}");
}

#[test]
#[ignore = "hits live Extended public WebSocket v1 streams"]
fn tier0_public_ws_v1_strict_serde() {
  let network = live_network();
  let http = http_client(network);
  let market = pick_active_perp_market(&http);
  let options = live_ws_options(network);
  let mut failures: Vec<String> = Vec::new();

  // 1. Full L2 orderbook stream immediately sends an initial SNAPSHOT on both Mainnet and Testnet.
  let ob_stream = WsV1Stream::Orderbooks(WsV1OrderbooksStream::new().with_market(market.clone()));
  match TungsteniteWsV1Client::connect_default(ob_stream, &options) {
    Ok(mut ob_client) => {
      let deadline = Instant::now() + Duration::from_secs(20);
      let mut book = L2BookState::new(market.clone());
      let mut got_ob = false;
      while Instant::now() < deadline && !got_ob {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match ob_client.next_events::<WsOrderBookData>(Some(remaining.min(Duration::from_secs(5))))
        {
          Ok(Some(events)) => {
            for ev in events {
              if let WsV1Event::Message(env) = ev {
                if env.data().market() != &market {
                  record_failure(
                    &mut failures,
                    "WS v1 orderbooks",
                    format!(
                      "expected market {}, got {}",
                      market.as_str(),
                      env.data().market().as_str()
                    ),
                  );
                }
                if env.seq() < 1 {
                  record_failure(&mut failures, "WS v1 orderbooks", "seq < 1");
                }
                if let Err(err) = book.apply_ws_v1_envelope(&env) {
                  record_failure(&mut failures, "WS v1 orderbooks (apply L2BookState)", err);
                }
                got_ob = true;
                break;
              }
            }
          }
          Ok(None) => {}
          Err(err) => {
            record_failure(&mut failures, "WS v1 orderbooks", format_ws_error(&err));
            break;
          }
        }
      }
      if !got_ob {
        record_failure(
          &mut failures,
          "WS v1 orderbooks",
          format!("no frame received for {} on {network:?}", market.as_str()),
        );
      }
      let _ = ob_client.close();
    }
    Err(err) => record_failure(
      &mut failures,
      "WS v1 orderbooks (connect)",
      format_ws_error(&err),
    ),
  }

  // 2. Mark price stream emits `MP` frames continuously on both Mainnet and Testnet.
  match TungsteniteWsV1Client::connect_default(
    WsV1Stream::MarkPrices(Some(market.clone())),
    &options,
  ) {
    Ok(mut mark_client) => {
      let deadline = Instant::now() + Duration::from_secs(20);
      let mut got_mark = false;
      while Instant::now() < deadline && !got_mark {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match mark_client.next_events::<WsPriceData>(Some(remaining.min(Duration::from_secs(5)))) {
          Ok(Some(events)) => {
            for ev in events {
              if let WsV1Event::Message(env) = ev {
                if env.data().market() != &market || env.data().price().is_zero() || env.seq() < 1 {
                  record_failure(
                    &mut failures,
                    "WS v1 prices/mark",
                    format!(
                      "invalid mark price envelope: market={}, price={}, seq={}",
                      env.data().market().as_str(),
                      env.data().price(),
                      env.seq()
                    ),
                  );
                }
                got_mark = true;
                break;
              }
            }
          }
          Ok(None) => {}
          Err(err) => {
            record_failure(&mut failures, "WS v1 prices/mark", format_ws_error(&err));
            break;
          }
        }
      }
      if !got_mark {
        record_failure(
          &mut failures,
          "WS v1 prices/mark",
          format!("no frame received for {} on {network:?}", market.as_str()),
        );
      }
      let _ = mark_client.close();
    }
    Err(err) => record_failure(
      &mut failures,
      "WS v1 prices/mark (connect)",
      format_ws_error(&err),
    ),
  }

  // 3. Index price stream emits `IP` frames continuously on both Mainnet and Testnet.
  match TungsteniteWsV1Client::connect_default(
    WsV1Stream::IndexPrices(Some(market.clone())),
    &options,
  ) {
    Ok(mut idx_client) => {
      let deadline = Instant::now() + Duration::from_secs(20);
      let mut got_idx = false;
      while Instant::now() < deadline && !got_idx {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match idx_client.next_events::<WsPriceData>(Some(remaining.min(Duration::from_secs(5)))) {
          Ok(Some(events)) => {
            for ev in events {
              if let WsV1Event::Message(env) = ev {
                if env.data().market() != &market || env.data().price().is_zero() || env.seq() < 1 {
                  record_failure(
                    &mut failures,
                    "WS v1 prices/index",
                    format!(
                      "invalid index price envelope: market={}, price={}, seq={}",
                      env.data().market().as_str(),
                      env.data().price(),
                      env.seq()
                    ),
                  );
                }
                got_idx = true;
                break;
              }
            }
          }
          Ok(None) => {}
          Err(err) => {
            record_failure(&mut failures, "WS v1 prices/index", format_ws_error(&err));
            break;
          }
        }
      }
      if !got_idx {
        record_failure(
          &mut failures,
          "WS v1 prices/index",
          format!("no frame received for {} on {network:?}", market.as_str()),
        );
      }
      let _ = idx_client.close();
    }
    Err(err) => record_failure(
      &mut failures,
      "WS v1 prices/index (connect)",
      format_ws_error(&err),
    ),
  }

  // 4. Public trades stream pushes recent trades immediately on connect on both networks.
  match TungsteniteWsV1Client::connect_default(
    WsV1Stream::PublicTrades(Some(market.clone())),
    &options,
  ) {
    Ok(mut trades_client) => {
      let deadline = Instant::now() + Duration::from_secs(20);
      let mut got_trades = false;
      while Instant::now() < deadline && !got_trades {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match trades_client
          .next_events::<ThinVec<PublicTrade>>(Some(remaining.min(Duration::from_secs(5))))
        {
          Ok(Some(events)) => {
            for ev in events {
              if let WsV1Event::Message(env) = ev {
                if env.seq() < 1 {
                  record_failure(&mut failures, "WS v1 publicTrades", "seq < 1");
                }
                got_trades = true;
                break;
              }
            }
          }
          Ok(None) => {}
          Err(err) => {
            record_failure(&mut failures, "WS v1 publicTrades", format_ws_error(&err));
            break;
          }
        }
      }
      if !got_trades {
        record_failure(
          &mut failures,
          "WS v1 publicTrades",
          format!("no frame received for {} on {network:?}", market.as_str()),
        );
      }
      let _ = trades_client.close();
    }
    Err(err) => record_failure(
      &mut failures,
      "WS v1 publicTrades (connect)",
      format_ws_error(&err),
    ),
  }

  // 5. Mark-price candles stream pushes live 1-minute bars on both networks.
  let candle_stream = WsV1Stream::Candles(WsV1CandlesStream::new(
    market.clone(),
    CandleType::MarkPrices,
    CandleInterval::Pt1m,
  ));
  match TungsteniteWsV1Client::connect_default(candle_stream, &options) {
    Ok(mut candles_client) => {
      let deadline = Instant::now() + Duration::from_secs(20);
      let mut got_candles = false;
      while Instant::now() < deadline && !got_candles {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match candles_client
          .next_events::<ThinVec<Candle>>(Some(remaining.min(Duration::from_secs(5))))
        {
          Ok(Some(events)) => {
            for ev in events {
              if let WsV1Event::Message(env) = ev {
                if env.seq() < 1 {
                  record_failure(&mut failures, "WS v1 candles", "seq < 1");
                }
                got_candles = true;
                break;
              }
            }
          }
          Ok(None) => {}
          Err(err) => {
            record_failure(&mut failures, "WS v1 candles", format_ws_error(&err));
            break;
          }
        }
      }
      if !got_candles {
        record_failure(
          &mut failures,
          "WS v1 candles",
          format!("no frame received for {} on {network:?}", market.as_str()),
        );
      }
      let _ = candles_client.close();
    }
    Err(err) => record_failure(
      &mut failures,
      "WS v1 candles (connect)",
      format_ws_error(&err),
    ),
  }

  assert!(
    failures.is_empty(),
    "tier0_public_ws_v1_strict_serde ({network:?}, market={}): {} failure(s):\n- {}",
    market.as_str(),
    failures.len(),
    failures.join("\n- ")
  );

  eprintln!(
    "tier0_public_ws_v1_strict_serde ({network:?}, market={}): OK",
    market.as_str()
  );
}

#[cfg(feature = "tokio-tungstenite")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "hits live Extended public WebSocket v1 streams via tokio-tungstenite"]
async fn tier0_public_ws_v1_strict_serde_async() {
  let network = live_network();
  let http = http_client(network);
  let market = pick_active_perp_market(&http);
  let options = live_ws_options(network);
  let mut failures: Vec<String> = Vec::new();

  // 1. Async WS v1 orderbooks snapshot + L2BookState application.
  let ob_stream = WsV1Stream::Orderbooks(WsV1OrderbooksStream::new().with_market(market.clone()));
  match TokioTungsteniteWsV1Client::connect_default(ob_stream, &options).await {
    Ok(mut ob_client) => {
      let deadline = Instant::now() + Duration::from_secs(20);
      let mut book = L2BookState::new(market.clone());
      let mut got_ob = false;
      while Instant::now() < deadline && !got_ob {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(
          remaining.min(Duration::from_secs(5)),
          ob_client.next_events::<WsOrderBookData>(),
        )
        .await
        {
          Ok(Ok(events)) => {
            for ev in events {
              if let WsV1Event::Message(env) = ev {
                if env.data().market() != &market {
                  record_failure(
                    &mut failures,
                    "async WS v1 orderbooks",
                    format!(
                      "expected market {}, got {}",
                      market.as_str(),
                      env.data().market().as_str()
                    ),
                  );
                }
                if let Err(err) = book.apply_ws_v1_envelope(&env) {
                  record_failure(&mut failures, "async WS v1 orderbooks (L2BookState)", err);
                }
                got_ob = true;
                break;
              }
            }
          }
          Ok(Err(err)) => {
            record_failure(
              &mut failures,
              "async WS v1 orderbooks",
              format_ws_error(&err),
            );
            break;
          }
          Err(_) => {}
        }
      }
      if !got_ob {
        record_failure(
          &mut failures,
          "async WS v1 orderbooks",
          format!("no frame received for {} on {network:?}", market.as_str()),
        );
      }
      let _ = ob_client.close().await;
    }
    Err(err) => record_failure(
      &mut failures,
      "async WS v1 orderbooks (connect)",
      format_ws_error(&err),
    ),
  }

  // 2. Async WS v1 mark prices stream.
  match TokioTungsteniteWsV1Client::connect_default(
    WsV1Stream::MarkPrices(Some(market.clone())),
    &options,
  )
  .await
  {
    Ok(mut mark_client) => {
      let deadline = Instant::now() + Duration::from_secs(20);
      let mut got_mark = false;
      while Instant::now() < deadline && !got_mark {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(
          remaining.min(Duration::from_secs(5)),
          mark_client.next_events::<WsPriceData>(),
        )
        .await
        {
          Ok(Ok(events)) => {
            for ev in events {
              if let WsV1Event::Message(env) = ev {
                if env.data().market() != &market || env.data().price().is_zero() {
                  record_failure(
                    &mut failures,
                    "async WS v1 prices/mark",
                    format!(
                      "invalid mark price payload: market={}, price={}",
                      env.data().market().as_str(),
                      env.data().price()
                    ),
                  );
                }
                got_mark = true;
                break;
              }
            }
          }
          Ok(Err(err)) => {
            record_failure(
              &mut failures,
              "async WS v1 prices/mark",
              format_ws_error(&err),
            );
            break;
          }
          Err(_) => {}
        }
      }
      if !got_mark {
        record_failure(
          &mut failures,
          "async WS v1 prices/mark",
          format!("no frame received for {} on {network:?}", market.as_str()),
        );
      }
      let _ = mark_client.close().await;
    }
    Err(err) => record_failure(
      &mut failures,
      "async WS v1 prices/mark (connect)",
      format_ws_error(&err),
    ),
  }

  assert!(
    failures.is_empty(),
    "tier0_public_ws_v1_strict_serde_async ({network:?}, market={}): {} failure(s):\n- {}",
    market.as_str(),
    failures.len(),
    failures.join("\n- ")
  );

  eprintln!(
    "tier0_public_ws_v1_strict_serde_async ({network:?}, market={}): OK",
    market.as_str()
  );
}

#[test]
#[ignore = "hits live Extended public WebSocket v2 RPC stream"]
fn tier0_public_ws_v2_strict_serde() {
  let network = live_network();
  let http = http_client(network);
  let market = pick_active_perp_market(&http);
  let options = live_ws_options(network);
  let mut client = TungsteniteWsV2Client::connect_default(&options).expect("connect WS v2 /v2/rpc");

  let mut failures: Vec<String> = Vec::new();
  let _ = client.request_ping().expect("send WS v2 ping");

  let book_topic = client
    .subscribe(WsV2SubscribeParams::Orderbooks(
      WsV2OrderbooksSelector::new()
        .with_market(market.clone())
        .with_depth(WsV2BookDepth::Top),
    ))
    .expect("subscribe WS v2 orderbooks");
  let mark_topic = client
    .subscribe(WsV2SubscribeParams::Prices(
      WsV2PricesSelector::new(WsV2PriceType::Mark).with_market(market.clone()),
    ))
    .expect("subscribe WS v2 prices.mark");
  let index_topic = client
    .subscribe(WsV2SubscribeParams::Prices(
      WsV2PricesSelector::new(WsV2PriceType::Index).with_market(market.clone()),
    ))
    .expect("subscribe WS v2 prices.index");
  let trades_topic = client
    .subscribe(WsV2SubscribeParams::Trades(
      WsV2MarketSelector::new().with_market(market.clone()),
    ))
    .expect("subscribe WS v2 trades");
  let candles_topic = client
    .subscribe(WsV2SubscribeParams::Candles(WsV2CandlesSelector::new(
      WsV2CandleType::Mark,
      market.clone(),
      CandleInterval::Pt1m,
    )))
    .expect("subscribe WS v2 candles");
  let funding_topic = client
    .subscribe(WsV2SubscribeParams::FundingRates(
      WsV2MarketSelector::new().with_market(market.clone()),
    ))
    .expect("subscribe WS v2 funding-rates");

  let expected_topics: BTreeSet<String> = [
    book_topic.as_str(),
    mark_topic.as_str(),
    index_topic.as_str(),
    trades_topic.as_str(),
    candles_topic.as_str(),
    funding_topic.as_str(),
  ]
  .into_iter()
  .map(str::to_owned)
  .collect();

  let _ = client
    .request_list_subscriptions()
    .expect("send WS v2 list-subscriptions");

  let mut saw_pong = false;
  let mut confirmed: BTreeSet<String> = BTreeSet::new();
  let mut saw_listed = false;
  let mut saw_book = false;
  let mut saw_mark = false;
  let mut saw_index = false;
  let mut saw_trades = false;
  let mut saw_candles = false;
  let mut book = L2BookState::new(market.clone());

  let deadline = Instant::now() + Duration::from_secs(25);
  while Instant::now() < deadline
    && !(saw_pong
      && confirmed.len() == expected_topics.len()
      && saw_listed
      && saw_book
      && saw_mark
      && saw_index
      && saw_trades
      && saw_candles)
  {
    let remaining = deadline.saturating_duration_since(Instant::now());
    match client.next_event(Some(remaining.min(Duration::from_secs(5)))) {
      Ok(Some(ev)) => match ev {
        WsV2Event::Pong(_) => saw_pong = true,
        WsV2Event::Subscribed(t) => {
          confirmed.insert(t.as_str().to_owned());
        }
        WsV2Event::SubscriptionsListed(list) => {
          if !list.iter().any(|item| item.as_str() == book_topic.as_str()) {
            record_failure(
              &mut failures,
              "WS v2 list-subscriptions",
              format!(
                "expected {} in list-subscriptions result",
                book_topic.as_str()
              ),
            );
          }
          saw_listed = true;
        }
        WsV2Event::Push(push) => match &*push {
          WsV2PushMessage::OrderbookSnapshot(env) | WsV2PushMessage::OrderbookDelta(env) => {
            if let Err(err) = book.apply_ws_v2_push(env) {
              record_failure(&mut failures, "WS v2 orderbooks (L2BookState)", err);
            }
            saw_book = true;
          }
          WsV2PushMessage::MarkPrice(env) => {
            if env.data().is_none_or(|d| d.price().is_zero()) {
              record_failure(&mut failures, "WS v2 PRICES.MP", "missing or zero price");
            }
            saw_mark = true;
          }
          WsV2PushMessage::IndexPrice(env) => {
            if env.data().is_none_or(|d| d.price().is_zero()) {
              record_failure(&mut failures, "WS v2 PRICES.IP", "missing or zero price");
            }
            saw_index = true;
          }
          WsV2PushMessage::Trades(_) => saw_trades = true,
          WsV2PushMessage::Candles(_) => saw_candles = true,
          WsV2PushMessage::FundingRates(_) => {}
          other => record_failure(
            &mut failures,
            "WS v2 push",
            format!("unexpected WS v2 push variant: {other:?}"),
          ),
        },
        WsV2Event::RpcError(err) => {
          record_failure(&mut failures, "WS v2 RPC error", format!("{err:?}"));
          break;
        }
        WsV2Event::SequenceGap(gap) => {
          record_failure(&mut failures, "WS v2 sequence gap", format!("{gap:?}"));
          break;
        }
        WsV2Event::PingTimeout => {
          record_failure(&mut failures, "WS v2", "ping timeout");
          break;
        }
        WsV2Event::SilenceTimeout => {
          record_failure(&mut failures, "WS v2", "silence timeout");
          break;
        }
        _ => {}
      },
      Ok(None) => {}
      Err(err) => {
        record_failure(&mut failures, "WS v2 next_event", format_ws_error(&err));
        break;
      }
    }
  }

  if !saw_pong {
    record_failure(&mut failures, "WS v2", "missing pong");
  }
  for expected in &expected_topics {
    if !confirmed.contains(expected) {
      record_failure(
        &mut failures,
        "WS v2 subscribe",
        format!("missing subscribed ACK for `{expected}`"),
      );
    }
  }
  if !saw_listed {
    record_failure(&mut failures, "WS v2", "missing list-subscriptions result");
  }
  if !saw_book {
    record_failure(&mut failures, "WS v2", "missing orderbook push");
  }
  if !saw_mark {
    record_failure(&mut failures, "WS v2", "missing PRICES.MP push");
  }
  if !saw_index {
    record_failure(&mut failures, "WS v2", "missing PRICES.IP push");
  }
  if !saw_trades {
    record_failure(&mut failures, "WS v2", "missing TRADES push");
  }
  if !saw_candles {
    record_failure(&mut failures, "WS v2", "missing CANDLES push");
  }

  if client
    .unsubscribe(book_topic.as_str())
    .unwrap_or_else(|err| {
      record_failure(&mut failures, "WS v2 unsubscribe", format_ws_error(&err));
      false
    })
  {
    let unsub_deadline = Instant::now() + Duration::from_secs(15);
    let mut saw_unsubscribed = false;
    while Instant::now() < unsub_deadline && !saw_unsubscribed {
      let remaining = unsub_deadline.saturating_duration_since(Instant::now());
      match client.next_event(Some(remaining.min(Duration::from_secs(5)))) {
        Ok(Some(WsV2Event::Unsubscribed(t))) if t.as_str() == book_topic.as_str() => {
          saw_unsubscribed = true;
        }
        Ok(Some(WsV2Event::RpcError(err))) => {
          record_failure(
            &mut failures,
            "WS v2 unsubscribe RPC error",
            format!("{err:?}"),
          );
          break;
        }
        Ok(_) => {}
        Err(err) => {
          record_failure(
            &mut failures,
            "WS v2 unsubscribe next_event",
            format_ws_error(&err),
          );
          break;
        }
      }
    }
    if !saw_unsubscribed {
      record_failure(&mut failures, "WS v2", "missing unsubscribed ACK");
    }
  }

  let _ = client.close();
  assert!(
    failures.is_empty(),
    "tier0_public_ws_v2_strict_serde ({network:?}, market={}): {} failure(s):\n- {}",
    market.as_str(),
    failures.len(),
    failures.join("\n- ")
  );
  eprintln!(
    "tier0_public_ws_v2_strict_serde ({network:?}, market={}): OK",
    market.as_str()
  );
}

#[cfg(feature = "tokio-tungstenite")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "hits live Extended public WebSocket v2 RPC stream via tokio-tungstenite"]
async fn tier0_public_ws_v2_strict_serde_async() {
  let network = live_network();
  let http = http_client(network);
  let market = pick_active_perp_market(&http);
  let options = live_ws_options(network);
  let mut client = TokioTungsteniteWsV2Client::connect_default(&options)
    .await
    .expect("async connect WS v2 /v2/rpc");

  let mut failures: Vec<String> = Vec::new();
  let _ = client.request_ping().await.expect("async send WS v2 ping");

  let book_topic = client
    .subscribe(WsV2SubscribeParams::Orderbooks(
      WsV2OrderbooksSelector::new()
        .with_market(market.clone())
        .with_depth(WsV2BookDepth::Top),
    ))
    .await
    .expect("async subscribe WS v2 orderbooks");
  let mark_topic = client
    .subscribe(WsV2SubscribeParams::Prices(
      WsV2PricesSelector::new(WsV2PriceType::Mark).with_market(market.clone()),
    ))
    .await
    .expect("async subscribe WS v2 prices.mark");
  let _ = client
    .request_list_subscriptions()
    .await
    .expect("async send WS v2 list-subscriptions");

  let mut saw_pong = false;
  let mut confirmed: BTreeSet<String> = BTreeSet::new();
  let mut saw_listed = false;
  let mut saw_book = false;
  let mut saw_mark = false;
  let mut book = L2BookState::new(market.clone());

  let deadline = Instant::now() + Duration::from_secs(20);
  while Instant::now() < deadline
    && !(saw_pong && confirmed.len() == 2 && saw_listed && saw_book && saw_mark)
  {
    let remaining = deadline.saturating_duration_since(Instant::now());
    match tokio::time::timeout(remaining.min(Duration::from_secs(5)), client.next_event()).await {
      Ok(Ok(ev)) => match ev {
        WsV2Event::Pong(_) => saw_pong = true,
        WsV2Event::Subscribed(t) => {
          confirmed.insert(t.as_str().to_owned());
        }
        WsV2Event::SubscriptionsListed(list) => {
          if !list.iter().any(|item| item.as_str() == book_topic.as_str()) {
            record_failure(
              &mut failures,
              "async WS v2 list-subscriptions",
              format!(
                "expected {} in list-subscriptions result",
                book_topic.as_str()
              ),
            );
          }
          saw_listed = true;
        }
        WsV2Event::Push(push) => match &*push {
          WsV2PushMessage::OrderbookSnapshot(env) | WsV2PushMessage::OrderbookDelta(env) => {
            if let Err(err) = book.apply_ws_v2_push(env) {
              record_failure(&mut failures, "async WS v2 orderbooks (L2BookState)", err);
            }
            saw_book = true;
          }
          WsV2PushMessage::MarkPrice(env) => {
            if env.data().is_none_or(|d| d.price().is_zero()) {
              record_failure(
                &mut failures,
                "async WS v2 PRICES.MP",
                "missing or zero price",
              );
            }
            saw_mark = true;
          }
          other => record_failure(
            &mut failures,
            "async WS v2 push",
            format!("unexpected async WS v2 push variant: {other:?}"),
          ),
        },
        WsV2Event::RpcError(err) => {
          record_failure(&mut failures, "async WS v2 RPC error", format!("{err:?}"));
          break;
        }
        WsV2Event::SequenceGap(gap) => {
          record_failure(
            &mut failures,
            "async WS v2 sequence gap",
            format!("{gap:?}"),
          );
          break;
        }
        WsV2Event::PingTimeout => {
          record_failure(&mut failures, "async WS v2", "ping timeout");
          break;
        }
        WsV2Event::SilenceTimeout => {
          record_failure(&mut failures, "async WS v2", "silence timeout");
          break;
        }
        _ => {}
      },
      Ok(Err(err)) => {
        record_failure(
          &mut failures,
          "async WS v2 next_event",
          format_ws_error(&err),
        );
        break;
      }
      Err(_) => {}
    }
  }

  if !saw_pong {
    record_failure(&mut failures, "async WS v2", "missing pong");
  }
  for expected in [book_topic.as_str(), mark_topic.as_str()] {
    if !confirmed.contains(expected) {
      record_failure(
        &mut failures,
        "async WS v2 subscribe",
        format!("missing subscribed ACK for `{expected}`"),
      );
    }
  }
  if !saw_listed {
    record_failure(
      &mut failures,
      "async WS v2",
      "missing list-subscriptions result",
    );
  }
  if !saw_book {
    record_failure(&mut failures, "async WS v2", "missing orderbook push");
  }
  if !saw_mark {
    record_failure(&mut failures, "async WS v2", "missing PRICES.MP push");
  }

  if client
    .unsubscribe(book_topic.as_str())
    .await
    .unwrap_or_else(|err| {
      record_failure(
        &mut failures,
        "async WS v2 unsubscribe",
        format_ws_error(&err),
      );
      false
    })
  {
    let unsub_deadline = Instant::now() + Duration::from_secs(15);
    let mut saw_unsubscribed = false;
    while Instant::now() < unsub_deadline && !saw_unsubscribed {
      let remaining = unsub_deadline.saturating_duration_since(Instant::now());
      match tokio::time::timeout(remaining.min(Duration::from_secs(5)), client.next_event()).await {
        Ok(Ok(WsV2Event::Unsubscribed(t))) if t.as_str() == book_topic.as_str() => {
          saw_unsubscribed = true;
        }
        Ok(Ok(WsV2Event::RpcError(err))) => {
          record_failure(
            &mut failures,
            "async WS v2 unsubscribe RPC error",
            format!("{err:?}"),
          );
          break;
        }
        Ok(Ok(_)) => {}
        Ok(Err(err)) => {
          record_failure(
            &mut failures,
            "async WS v2 unsubscribe next_event",
            format_ws_error(&err),
          );
          break;
        }
        Err(_) => {}
      }
    }
    if !saw_unsubscribed {
      record_failure(&mut failures, "async WS v2", "missing unsubscribed ACK");
    }
  }

  let _ = client.close().await;
  assert!(
    failures.is_empty(),
    "tier0_public_ws_v2_strict_serde_async ({network:?}, market={}): {} failure(s):\n- {}",
    market.as_str(),
    failures.len(),
    failures.join("\n- ")
  );
  eprintln!(
    "tier0_public_ws_v2_strict_serde_async ({network:?}, market={}): OK",
    market.as_str()
  );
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
  let res = client.execute(op);
  pace();
  match res {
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
) -> Option<Op::Response> {
  let res = client.execute(op);
  pace();
  match res {
    Ok(resp) => {
      *passed += 1;
      Some(resp.into_body())
    }
    Err(HttpClientError::Decode(ref failed)) if failed.response().status_code() == 404 => {
      eprintln!("{name}: HTTP 404 ({note_404})");
      *passed += 1;
      None
    }
    Err(err) => {
      failures.push(format!("{name}: {}", format_http_error(&err)));
      None
    }
  }
}

fn check_http_allow_statuses_or_codes<Op: HttpOperation>(
  client: &UreqHttpClient,
  name: &str,
  allowed_statuses: &[u16],
  allowed_codes: &[ErrorCode],
  op: &Op,
  passed: &mut usize,
  failures: &mut Vec<String>,
) -> Option<Op::Response> {
  let res = client.execute(op);
  pace();
  match res {
    Ok(resp) => {
      *passed += 1;
      Some(resp.into_body())
    }
    Err(HttpClientError::Decode(ref failed)) => {
      let status = failed.response().status_code();
      if let DecodeError::Envelope(EnvelopeError::Api(api)) = failed.error()
        && allowed_codes.contains(&api.code())
      {
        eprintln!(
          "{name}: expected API refusal code={} (HTTP {status})",
          api.code()
        );
        *passed += 1;
        return None;
      }
      if allowed_statuses.contains(&status) {
        eprintln!(
          "{name}: allowed HTTP {status} ({})",
          format_decode_error(failed.error())
        );
        *passed += 1;
        return None;
      }
      failures.push(format!(
        "{name}: {} (HTTP {status})",
        format_decode_error(failed.error())
      ));
      None
    }
    Err(err) => {
      failures.push(format!("{name}: {}", format_http_error(&err)));
      None
    }
  }
}

fn signer_python() -> String {
  env::var("XTENCURL_SIGNER_PYTHON").unwrap_or_else(|_| String::from("python3"))
}

fn signer_script_path() -> std::path::PathBuf {
  std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    .parent()
    .expect("workspace root")
    .join("ci")
    .join("mint_testnet_order.py")
}

fn invoke_signer(op: &str, params: &serde_json::Value, ephemeral: bool) -> Result<String, String> {
  let mut cmd = Command::new(signer_python());
  cmd
    .arg("-B")
    .arg(signer_script_path())
    .arg("sign")
    .arg("--op")
    .arg(op)
    .arg("--params-json")
    .arg(params.to_string());
  if ephemeral {
    cmd.arg("--ephemeral");
  }
  let output = cmd
    .output()
    .map_err(|err| format!("spawn signer for `{op}` failed: {err}"))?;
  if !output.status.success() {
    let stderr = String::from_utf8_lossy(&output.stderr);
    return Err(format!(
      "signer `{op}` exited with {}: {}",
      output.status,
      stderr.trim()
    ));
  }
  let stdout = String::from_utf8(output.stdout)
    .map_err(|err| format!("signer `{op}` emitted non-UTF-8 stdout: {err}"))?;
  let trimmed = stdout.trim();
  if trimmed.is_empty() {
    return Err(format!("signer `{op}` returned empty payload"));
  }
  Ok(trimmed.to_owned())
}

fn wait_for_order_not_open(client: &UreqHttpClient, order_id: OrderId) -> Result<(), String> {
  let deadline = Instant::now() + Duration::from_secs(8);
  while Instant::now() < deadline {
    let open = client
      .execute(&GetOpenOrders::new())
      .map_err(|err| format!("GetOpenOrders poll failed: {}", format_http_error(&err)))?
      .into_body();
    pace();
    if !open.iter().any(|o| o.id() == order_id) {
      return Ok(());
    }
    thread::sleep(Duration::from_millis(300));
  }
  Err(format!("order {order_id} remained open after cancellation"))
}

fn pick_non_rfq_active_perp(markets: &[Market]) -> Option<&Market> {
  markets
    .iter()
    .find(|m| {
      m.name().as_str() == "BTC-USD"
        && m.active()
        && m.is_perpetual()
        && !m.is_rfq()
        && m.market_stats().mark_price().is_positive()
    })
    .or_else(|| {
      markets.iter().find(|m| {
        m.active() && m.is_perpetual() && !m.is_rfq() && m.market_stats().mark_price().is_positive()
      })
    })
}

fn expect_refused_op<Op: HttpOperation>(
  client: &UreqHttpClient,
  label: &str,
  op: &Op,
  expected_codes: &[ErrorCode],
  failures: &mut Vec<String>,
) {
  let res = client.execute(op);
  pace();
  match res {
    Ok(_) => {
      failures.push(format!(
        "{label}: UNEXPECTED SUCCESS — server accepted an operation that must be refused"
      ));
    }
    Err(HttpClientError::Decode(failed)) => {
      let status = failed.response().status_code();
      match failed.error() {
        DecodeError::Envelope(EnvelopeError::Api(api)) => {
          eprintln!("REFUSED {label}: code={} (HTTP {status})", api.code());
          if !expected_codes.contains(&api.code()) {
            failures.push(format!(
              "{label}: unexpected refusal code {} (HTTP {status}, expected one of {expected_codes:?})",
              api.code()
            ));
          }
        }
        other => {
          let body_preview: String = String::from_utf8_lossy(failed.response().body())
            .chars()
            .take(180)
            .collect();
          failures.push(format!(
            "{label}: non-API-envelope error (HTTP {status}): {} (body={body_preview:?})",
            format_decode_error(other)
          ));
        }
      }
    }
    Err(err) => {
      failures.push(format!("{label}: {}", format_http_error(&err)));
    }
  }
}

#[test]
#[ignore = "hits live Extended Testnet strictly read-only authenticated endpoints"]
fn tier1_testnet_private_read_strict_serde() {
  let api_key = testnet_api_key();
  let client = http_client(Network::Testnet).with_api_key(api_key.clone());

  let mut passed = 0usize;
  let mut failures: Vec<String> = Vec::new();

  let target_market = pick_active_perp_market(&client);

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
  let _ = check_http_allow_404(
    &client,
    "GetBalance",
    "zero-balance/unfunded testnet account",
    &GetBalance,
    &mut passed,
    &mut failures,
  );
  let _ = check_http_allow_404(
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
  let orders_history = check_http(
    &client,
    "GetOrdersHistory",
    &GetOrdersHistory::new().with_limit(10),
    &mut passed,
    &mut failures,
  );

  if let Some(first_order) = orders_history.as_ref().and_then(|page| page.data().first()) {
    let _ = check_http(
      &client,
      "GetOrderById",
      &GetOrderById::new(first_order.id()),
      &mut passed,
      &mut failures,
    );
    let _ = check_http(
      &client,
      "GetOrdersByExternalId",
      &GetOrdersByExternalId::new(first_order.external_id().clone()),
      &mut passed,
      &mut failures,
    );
  } else {
    let _ = check_http_allow_statuses_or_codes(
      &client,
      "GetOrderById (empty history probe)",
      &[404],
      &[ErrorCode::ORDER_NOT_FOUND, ErrorCode::NOT_FOUND],
      &GetOrderById::new(OrderId::new(999_999_999_999)),
      &mut passed,
      &mut failures,
    );
    let _ = check_http_allow_statuses_or_codes(
      &client,
      "GetOrdersByExternalId (empty history probe)",
      &[404],
      &[ErrorCode::ORDER_NOT_FOUND, ErrorCode::NOT_FOUND],
      &GetOrdersByExternalId::new("xtencurl-ci-nonexistent-probe"),
      &mut passed,
      &mut failures,
    );
  }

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
    &GetTradingFees::new().with_markets(ThinVec::from_slice(core::slice::from_ref(&target_market))),
    &mut passed,
    &mut failures,
  );
  let _ = check_http(
    &client,
    "GetLeverage",
    &GetLeverage::new().with_markets(ThinVec::from_slice(&[target_market])),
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

  let _ = check_http_allow_404(
    &client,
    "GetRebatesStats",
    "no rebates data on testnet account",
    &GetRebatesStats,
    &mut passed,
    &mut failures,
  );

  let _ = check_http_allow_statuses_or_codes(
    &client,
    "GetBuilderTrades",
    &[403, 404],
    &[ErrorCode::FORBIDDEN, ErrorCode::NOT_FOUND],
    &GetBuilderTrades::new().with_limit(5),
    &mut passed,
    &mut failures,
  );

  let bridge_cfg = check_http_allow_statuses_or_codes(
    &client,
    "GetBridgeConfig",
    &[404],
    &[ErrorCode::BRIDGE_DISABLED, ErrorCode::NOT_FOUND],
    &GetBridgeConfig,
    &mut passed,
    &mut failures,
  );
  let chain_out = bridge_cfg
    .as_ref()
    .and_then(|cfg| cfg.chains().first())
    .map_or_else(
      || Utf8Bytes::copy_from_str("ARB"),
      |c| Utf8Bytes::copy_from_str(c.chain()),
    );
  let _ = check_http_allow_statuses_or_codes(
    &client,
    "GetBridgeQuote",
    &[400, 404],
    &[
      ErrorCode::BRIDGE_DISABLED,
      ErrorCode::CHAIN_NOT_SUPPORTED,
      ErrorCode::INVALID_PARAMETER,
      ErrorCode::NOT_FOUND,
    ],
    &GetBridgeQuote::new("STRK", chain_out, Decimal::TEN),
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
    "tier1_testnet_private_read_strict_serde: {} check(s) failed ({passed} passed, ws_v1_frames={decoded_frames}):\n- {}",
    failures.len(),
    failures.join("\n- ")
  );

  let account_count = accounts.as_ref().map_or(0, ThinVec::len);
  eprintln!(
    "tier1_testnet_private_read_strict_serde: OK (checks_passed={passed}, accounts={account_count}, ws_v1_frames={decoded_frames})"
  );
}

fn run_do_and_undo_account_and_settings(
  client: &UreqHttpClient,
  market: &Market,
  failures: &mut Vec<String>,
) {
  // 1. UpdateAccountInfo: snapshot -> write temporary description -> verify -> restore.
  match client.execute(&GetAccountInfo) {
    Ok(resp) => {
      pace();
      let orig_desc = Utf8Bytes::copy_from_str(resp.into_body().description());
      let temp_desc = if orig_desc.as_str() == "xtencurl-ci-probe" {
        Utf8Bytes::copy_from_str("xtencurl-ci-probe-alt")
      } else {
        Utf8Bytes::copy_from_str("xtencurl-ci-probe")
      };
      if let Err(err) = client.execute(&UpdateAccountInfo::new(
        UpdateAccountInfoRequest::new().with_description(temp_desc.clone()),
      )) {
        failures.push(format!(
          "UpdateAccountInfo (set): {}",
          format_http_error(&err)
        ));
      } else {
        pace();
        match client.execute(&GetAccountInfo) {
          Ok(check) => {
            pace();
            if check.into_body().description() != temp_desc.as_str() {
              failures.push(String::from(
                "UpdateAccountInfo: description did not reflect updated value",
              ));
            }
          }
          Err(err) => failures.push(format!(
            "GetAccountInfo (after update): {}",
            format_http_error(&err)
          )),
        }
        if let Err(err) = client.execute(&UpdateAccountInfo::new(
          UpdateAccountInfoRequest::new().with_description(orig_desc.clone()),
        )) {
          failures.push(format!(
            "UpdateAccountInfo (restore): {}",
            format_http_error(&err)
          ));
        } else {
          pace();
          match client.execute(&GetAccountInfo) {
            Ok(restored) => {
              pace();
              if restored.into_body().description() != orig_desc.as_str() {
                failures.push(String::from(
                  "UpdateAccountInfo: description did not restore to original value",
                ));
              }
            }
            Err(err) => failures.push(format!(
              "GetAccountInfo (after restore): {}",
              format_http_error(&err)
            )),
          }
        }
      }
    }
    Err(err) => failures.push(format!(
      "GetAccountInfo (before update): {}",
      format_http_error(&err)
    )),
  }

  // 2. UpdateLeverage: toggle flat perp market leverage -> verify -> restore.
  let mkt_name = market.name().clone();
  match client.execute(
    &GetLeverage::new().with_markets(ThinVec::from_slice(core::slice::from_ref(&mkt_name))),
  ) {
    Ok(resp) => {
      pace();
      let rows = resp.into_body();
      let orig_lev = rows
        .iter()
        .find(|r| r.market() == &mkt_name)
        .map_or(Decimal::from(5u32), |r| r.leverage());
      let max_lev = market.trading_config().max_leverage();
      let candidate = if orig_lev == Decimal::from(5u32) {
        Decimal::from(4u32)
      } else {
        Decimal::from(5u32)
      };
      let alt_lev = if candidate <= max_lev {
        candidate
      } else if orig_lev == Decimal::ONE {
        Decimal::from(2u32)
      } else {
        Decimal::ONE
      };

      if let Err(err) = client.execute(&UpdateLeverage::new(LeverageSetting::new(
        mkt_name.clone(),
        alt_lev,
      ))) {
        failures.push(format!("UpdateLeverage (set): {}", format_http_error(&err)));
      } else {
        pace();
        match client.execute(
          &GetLeverage::new().with_markets(ThinVec::from_slice(core::slice::from_ref(&mkt_name))),
        ) {
          Ok(after) => {
            pace();
            let got = after
              .into_body()
              .iter()
              .find(|r| r.market() == &mkt_name)
              .map(|r| r.leverage());
            if got != Some(alt_lev) {
              failures.push(format!(
                "UpdateLeverage: expected leverage {alt_lev} on {}, got {got:?}",
                mkt_name.as_str()
              ));
            }
          }
          Err(err) => failures.push(format!(
            "GetLeverage (after update): {}",
            format_http_error(&err)
          )),
        }

        if let Err(err) = client.execute(&UpdateLeverage::new(LeverageSetting::new(
          mkt_name.clone(),
          orig_lev,
        ))) {
          failures.push(format!(
            "UpdateLeverage (restore): {}",
            format_http_error(&err)
          ));
        } else {
          pace();
          match client.execute(
            &GetLeverage::new().with_markets(ThinVec::from_slice(core::slice::from_ref(&mkt_name))),
          ) {
            Ok(restored) => {
              pace();
              let got = restored
                .into_body()
                .iter()
                .find(|r| r.market() == &mkt_name)
                .map(|r| r.leverage());
              if got != Some(orig_lev) {
                failures.push(format!(
                  "UpdateLeverage: expected restored leverage {orig_lev} on {}, got {got:?}",
                  mkt_name.as_str()
                ));
              }
            }
            Err(err) => failures.push(format!(
              "GetLeverage (after restore): {}",
              format_http_error(&err)
            )),
          }
        }
      }
    }
    Err(err) => failures.push(format!(
      "GetLeverage (before update): {}",
      format_http_error(&err)
    )),
  }

  // 3. SetDeadMansSwitch: enable 600s countdown -> immediately disable (countdownTime=0).
  if let Err(err) = client.execute(&SetDeadMansSwitch::new(600)) {
    failures.push(format!(
      "SetDeadMansSwitch (enable 600s): {}",
      format_http_error(&err)
    ));
  }
  pace();
  if let Err(err) = client.execute(&SetDeadMansSwitch::disable()) {
    failures.push(format!(
      "SetDeadMansSwitch (disable): {}",
      format_http_error(&err)
    ));
  }
  pace();
}

fn mint_and_place_resting_order(
  client: &UreqHttpClient,
  market_name: &MarketName,
) -> Result<(OrderId, xtencurl::types::ExternalOrderId), String> {
  let payload = invoke_signer(
    "resting_order",
    &serde_json::json!({
      "market": market_name.as_str(),
      "side": "BUY",
      "post_only": true,
      "time_in_force": "GTT",
      "expire_secs": 600
    }),
    false,
  )?;
  let order: NewOrderRequest = DefaultJsonCodec::default()
    .decode_slice(payload.as_bytes())
    .map_err(|err| format!("decode resting NewOrderRequest: {err}"))?;
  if !order.post_only() || order.time_in_force() != TimeInForce::Gtt {
    return Err(String::from(
      "resting order must be post_only=true and time_in_force=GTT",
    ));
  }
  let placed = client
    .execute(&PlaceOrder::new(order.clone()))
    .map_err(|err| format!("PlaceOrder (resting): {}", format_http_error(&err)))?
    .into_body();
  pace();
  if placed.external_id() != order.id() {
    return Err(String::from(
      "PlaceOrder response external_id did not match request id",
    ));
  }
  Ok((placed.id(), placed.external_id().clone()))
}

fn run_do_and_undo_orders(
  client: &UreqHttpClient,
  market_name: &MarketName,
  failures: &mut Vec<String>,
) {
  // 1. Place resting Post-Only #1 -> GetOrdersByExternalId + GetOpenOrders -> CancelOrderByExternalId.
  match mint_and_place_resting_order(client, market_name) {
    Ok((id1, ext1)) => {
      match client.execute(&GetOrdersByExternalId::new(ext1.clone())) {
        Ok(resp) => {
          pace();
          if !resp.into_body().iter().any(|o| o.id() == id1) {
            failures.push(format!(
              "GetOrdersByExternalId: placed order {id1} not found"
            ));
          }
        }
        Err(err) => failures.push(format!(
          "GetOrdersByExternalId: {}",
          format_http_error(&err)
        )),
      }
      if let Err(err) = client.execute(&CancelOrderByExternalId::new(ext1)) {
        failures.push(format!(
          "CancelOrderByExternalId: {}",
          format_http_error(&err)
        ));
        let _ = client.execute(&MassCancelOrders::new(
          MassCancelRequest::new().with_cancel_all(true),
        ));
      } else {
        pace();
        if let Err(err) = wait_for_order_not_open(client, id1) {
          failures.push(format!("CancelOrderByExternalId verify: {err}"));
        }
      }
    }
    Err(err) => failures.push(format!("resting order #1 (CancelOrderByExternalId): {err}")),
  }

  // 2. Place resting Post-Only #2 -> GetOrderById -> CancelOrderById.
  match mint_and_place_resting_order(client, market_name) {
    Ok((id2, ext2)) => {
      match client.execute(&GetOrderById::new(id2)) {
        Ok(resp) => {
          pace();
          if resp.into_body().external_id() != &ext2 {
            failures.push(format!(
              "GetOrderById: external_id mismatch for order {id2}"
            ));
          }
        }
        Err(err) => failures.push(format!("GetOrderById: {}", format_http_error(&err))),
      }
      if let Err(err) = client.execute(&CancelOrderById::new(id2)) {
        failures.push(format!("CancelOrderById: {}", format_http_error(&err)));
        let _ = client.execute(&MassCancelOrders::new(
          MassCancelRequest::new().with_cancel_all(true),
        ));
      } else {
        pace();
        if let Err(err) = wait_for_order_not_open(client, id2) {
          failures.push(format!("CancelOrderById verify: {err}"));
        }
      }
    }
    Err(err) => failures.push(format!("resting order #2 (CancelOrderById): {err}")),
  }

  // 3. Place resting Post-Only #3 -> MassCancelOrders (by external_order_ids) -> verify empty.
  match mint_and_place_resting_order(client, market_name) {
    Ok((id3, ext3)) => {
      let mass_req = MassCancelRequest::new().with_external_order_ids(ThinVec::from_slice(&[ext3]));
      if let Err(err) = client.execute(&MassCancelOrders::new(mass_req)) {
        failures.push(format!("MassCancelOrders: {}", format_http_error(&err)));
        let _ = client.execute(&MassCancelOrders::new(
          MassCancelRequest::new().with_cancel_all(true),
        ));
      } else {
        pace();
        if let Err(err) = wait_for_order_not_open(client, id3) {
          failures.push(format!("MassCancelOrders verify: {err}"));
        }
      }
    }
    Err(err) => failures.push(format!("resting order #3 (MassCancelOrders): {err}")),
  }
}

fn run_refused_ops(
  client: &UreqHttpClient,
  non_rfq_market: &MarketName,
  failures: &mut Vec<String>,
) {
  // 1. PlaceRfqOrder on a non-RFQ market with an ephemeral Stark key.
  match invoke_signer(
    "rfq_order",
    &serde_json::json!({
      "market": non_rfq_market.as_str(),
      "post_only": true,
      "time_in_force": "GTT",
      "expire_secs": 300
    }),
    true,
  ) {
    Ok(payload) => {
      match DefaultJsonCodec::default().decode_slice::<NewOrderRequest>(payload.as_bytes()) {
        Ok(order) => {
          expect_refused_op(
            client,
            "PlaceRfqOrder (non-RFQ market, ephemeral key)",
            &PlaceRfqOrder::new(order),
            &[
              ErrorCode::ACTION_NOT_ALLOWED,
              ErrorCode::INVALID_STARKEX_SIGNATURE,
              ErrorCode::INVALID_STARKEX_PUBLIC_KEY,
              ErrorCode::RFQ_ORDER_INVALID,
            ],
            failures,
          );
        }
        Err(err) => failures.push(format!("PlaceRfqOrder decode signed payload: {err}")),
      }
    }
    Err(err) => failures.push(format!("PlaceRfqOrder signer: {err}")),
  }
  let _ = client.execute(&GetOpenOrders::new());
  pace();

  // 2. CreateTransfer (0.01 USDC, nonexistent recipient account/vault, ephemeral Stark key).
  match invoke_signer(
    "transfer",
    &serde_json::json!({
      "amount": "0.01",
      "to_account": 999_999_999,
      "to_vault": 999_999_999
    }),
    true,
  ) {
    Ok(payload) => {
      match DefaultJsonCodec::default().decode_slice::<TransferRequest>(payload.as_bytes()) {
        Ok(req) => {
          expect_refused_op(
            client,
            "CreateTransfer (0.01 USDC, nonexistent target, ephemeral key)",
            &CreateTransfer::new(req),
            &[
              ErrorCode::TRANSFER_RECIPIENT_NOT_FOUND,
              ErrorCode::TRANSFER_INVALID,
              ErrorCode::INVALID_ACCOUNT,
              ErrorCode::INVALID_STARKEX_SIGNATURE,
              ErrorCode::INVALID_STARKEX_PUBLIC_KEY,
              ErrorCode::BAD_REQUEST,
              ErrorCode::NOT_FOUND,
            ],
            failures,
          );
        }
        Err(err) => failures.push(format!("CreateTransfer decode signed payload: {err}")),
      }
    }
    Err(err) => failures.push(format!("CreateTransfer signer: {err}")),
  }
  let _ = client.execute(&GetAccountInfo);
  pace();

  // 3. CreateWithdrawal (0.01 USDC, short expiration < 14d, burn recipient 0x1, ephemeral key).
  match invoke_signer(
    "withdrawal",
    &serde_json::json!({
      "amount": "0.01",
      "expiration_offset_secs": 60,
      "recipient": "0x1"
    }),
    true,
  ) {
    Ok(payload) => {
      match DefaultJsonCodec::default().decode_slice::<WithdrawalRequest>(payload.as_bytes()) {
        Ok(req) => {
          expect_refused_op(
            client,
            "CreateWithdrawal (0.01 USDC, short expiry, burn recipient, ephemeral key)",
            &CreateWithdrawal::new(req),
            &[
              ErrorCode::WITHDRAWAL_EXPIRATION_TOO_SHORT,
              ErrorCode::WITHDRAWAL_INVALID,
              ErrorCode::INVALID_STARKEX_SIGNATURE,
              ErrorCode::INVALID_STARKEX_PUBLIC_KEY,
              ErrorCode::INVALID_PARAMETER,
              ErrorCode::BAD_REQUEST,
            ],
            failures,
          );
        }
        Err(err) => failures.push(format!("CreateWithdrawal decode signed payload: {err}")),
      }
    }
    Err(err) => failures.push(format!("CreateWithdrawal signer: {err}")),
  }
  let _ = client.execute(&GetAccountInfo);
  pace();

  // 4. CommitBridgeQuote (nonexistent nil UUID).
  expect_refused_op(
    client,
    "CommitBridgeQuote (nonexistent nil UUID)",
    &CommitBridgeQuote::new("00000000-0000-0000-0000-000000000000"),
    &[
      ErrorCode::BRIDGE_QUOTE_EXPIRED,
      ErrorCode::NOT_FOUND,
      ErrorCode::INVALID_PARAMETER,
      ErrorCode::BRIDGE_DISABLED,
      ErrorCode::BAD_REQUEST,
    ],
    failures,
  );
  let _ = client.execute(&GetAccountInfo);
  pace();
}

#[test]
#[ignore = "exercises all do-and-undo and refused-on-purpose Extended Testnet operations live"]
fn tier2_testnet_do_and_undo_and_refused_strict_serde() {
  let api_key = testnet_api_key();
  let client = http_client(Network::Testnet).with_api_key(api_key);
  let mut failures: Vec<String> = Vec::new();

  let markets = client
    .execute(&GetMarkets::new())
    .expect("GetMarkets")
    .into_body();
  pace();
  let target_market = pick_non_rfq_active_perp(markets.data().as_slice())
    .expect("expected at least one active non-RFQ perpetual market on Extended Testnet");

  run_do_and_undo_account_and_settings(&client, target_market, &mut failures);
  run_do_and_undo_orders(&client, target_market.name(), &mut failures);
  run_refused_ops(&client, target_market.name(), &mut failures);

  assert!(
    failures.is_empty(),
    "tier2_testnet_do_and_undo_and_refused_strict_serde: {} failure(s):\n- {}",
    failures.len(),
    failures.join("\n- ")
  );

  eprintln!(
    "tier2_testnet_do_and_undo_and_refused_strict_serde: OK (market={})",
    target_market.name().as_str()
  );
}

fn round_to_tick(value: Decimal, tick: Decimal, round_up: bool) -> Decimal {
  if tick.is_zero() {
    return value;
  }
  let Some(ratio) = value.checked_div(tick) else {
    return value;
  };
  let truncated = ratio
    .to_string()
    .split('.')
    .next()
    .and_then(|s| s.parse::<i64>().ok())
    .unwrap_or(1);
  let whole = Decimal::from(truncated);
  let ticks = if round_up && ratio > whole {
    whole + Decimal::ONE
  } else {
    whole
  };
  ticks.checked_mul(tick).unwrap_or(value)
}

fn run_pay_a_little_ioc_roundtrip(client: &UreqHttpClient) -> Result<(), String> {
  let markets = client
    .execute(&GetMarkets::new())
    .map_err(|err| format!("GetMarkets: {}", format_http_error(&err)))?
    .into_body();
  pace();

  // Scan active non-RFQ perpetuals for the narrowest two-sided orderbook within $25 notional.
  let mut best: Option<(Decimal, Market, Decimal, Decimal)> = None;
  let max_notional = Decimal::from(25u32);
  let max_spread_cost = Decimal::from_str_exact("0.50").expect("valid decimal");

  for m in markets.data().iter() {
    if !m.active() || !m.is_perpetual() || m.is_rfq() {
      continue;
    }
    let stats = m.market_stats();
    let bid = stats.bid_price();
    let ask = stats.ask_price();
    let mark = stats.mark_price();
    if !bid.is_positive() || !ask.is_positive() || ask < bid || !mark.is_positive() {
      continue;
    }
    let min_qty = m.trading_config().min_order_size();
    let Some(notional) = min_qty.checked_mul(ask) else {
      continue;
    };
    if notional > max_notional {
      continue;
    }
    let spread = ask - bid;
    let Some(est_spread_cost) = spread.checked_mul(min_qty) else {
      continue;
    };
    if est_spread_cost > max_spread_cost {
      continue;
    }
    let Some(rel_spread) = spread.checked_div(mark) else {
      continue;
    };
    let book = match client.execute(&GetOrderBook::new(m.name().clone())) {
      Ok(resp) => {
        pace();
        resp.into_body()
      }
      Err(_) => {
        pace();
        continue;
      }
    };
    let (Some(top_bid), Some(top_ask)) = (book.best_bid(), book.best_ask()) else {
      continue;
    };
    if top_bid.qty() < min_qty || top_ask.qty() < min_qty {
      continue;
    }
    if best
      .as_ref()
      .is_none_or(|(b_spread, _, _, _)| rel_spread < *b_spread)
    {
      best = Some((rel_spread, m.clone(), top_bid.price(), top_ask.price()));
    }
  }

  let (target_market, buy_px, sell_px, has_liquidity) = if let Some((_, m, bid, ask)) = best {
    let tick = m.trading_config().min_price_change();
    let cap = m.trading_config().limit_price_cap();
    let floor = m.trading_config().limit_price_floor();
    let slip = Decimal::from_str_exact("0.005").expect("valid decimal");
    let buy_bump = slip.min(cap);
    let sell_drop = slip.min(floor);
    let b_px = round_to_tick(
      ask.checked_mul(Decimal::ONE + buy_bump).unwrap_or(ask),
      tick,
      true,
    );
    let s_px = round_to_tick(
      bid.checked_mul(Decimal::ONE - sell_drop).unwrap_or(bid),
      tick,
      false,
    );
    (m, b_px, s_px, true)
  } else {
    let fallback = pick_non_rfq_active_perp(markets.data().as_slice())
      .ok_or_else(|| String::from("no active non-RFQ perpetual market available"))?
      .clone();
    let tick = fallback.trading_config().min_price_change();
    let mark = fallback.market_stats().mark_price();
    let px = round_to_tick(mark, tick, false);
    println!(
      "::warning::No active non-RFQ Extended Testnet perp market currently has a two-sided orderbook; submitting smallest-size IOC wire probe on {} (expected zero fill).",
      fallback.name().as_str()
    );
    (fallback, px, px, false)
  };

  let min_qty = target_market.trading_config().min_order_size();
  let buy_payload = invoke_signer(
    "ioc_order",
    &serde_json::json!({
      "market": target_market.name().as_str(),
      "side": "BUY",
      "post_only": false,
      "time_in_force": "IOC",
      "reduce_only": false,
      "expire_secs": 120,
      "qty": min_qty.to_string(),
      "price": buy_px.to_string()
    }),
    false,
  )?;
  let buy_order: NewOrderRequest = DefaultJsonCodec::default()
    .decode_slice(buy_payload.as_bytes())
    .map_err(|err| format!("decode IOC BUY NewOrderRequest: {err}"))?;
  let placed_buy = client
    .execute(&PlaceOrder::new(buy_order))
    .map_err(|err| format!("PlaceOrder (IOC BUY): {}", format_http_error(&err)))?
    .into_body();
  pace();

  thread::sleep(Duration::from_millis(800));
  let order_state = client
    .execute(&GetOrderById::new(placed_buy.id()))
    .map_err(|err| format!("GetOrderById (IOC BUY): {}", format_http_error(&err)))?
    .into_body();
  pace();

  let positions = client
    .execute(
      &GetPositions::new().with_markets(ThinVec::from_slice(core::slice::from_ref(
        target_market.name(),
      ))),
    )
    .map_err(|err| format!("GetPositions (after IOC BUY): {}", format_http_error(&err)))?
    .into_body();
  pace();

  let open_pos = positions.iter().find(|p| !p.size().is_zero());
  if let Some(pos) = open_pos {
    let close_side = match pos.side() {
      PositionSide::Long => "SELL",
      PositionSide::Short => "BUY",
    };
    let close_payload = invoke_signer(
      "ioc_order",
      &serde_json::json!({
        "market": target_market.name().as_str(),
        "side": close_side,
        "post_only": false,
        "time_in_force": "IOC",
        "reduce_only": true,
        "expire_secs": 120,
        "qty": pos.size().abs().to_string(),
        "price": sell_px.to_string()
      }),
      false,
    )?;
    let close_order: NewOrderRequest = DefaultJsonCodec::default()
      .decode_slice(close_payload.as_bytes())
      .map_err(|err| format!("decode reduce-only IOC close: {err}"))?;
    let _ = client
      .execute(&PlaceOrder::new(close_order))
      .map_err(|err| {
        format!(
          "PlaceOrder (reduce-only IOC close): {}",
          format_http_error(&err)
        )
      })?;
    pace();

    thread::sleep(Duration::from_millis(800));
    let after = client
      .execute(
        &GetPositions::new().with_markets(ThinVec::from_slice(core::slice::from_ref(
          target_market.name(),
        ))),
      )
      .map_err(|err| format!("GetPositions (after close): {}", format_http_error(&err)))?
      .into_body();
    pace();
    if after.iter().any(|p| !p.size().is_zero()) {
      return Err(format!(
        "position on {} remained open after reduce-only IOC close",
        target_market.name().as_str()
      ));
    }
    eprintln!(
      "tier2_testnet_pay_a_little_strict_serde: OK (filled & closed flat on {}, status={})",
      target_market.name().as_str(),
      order_state.status().as_str()
    );
  } else if has_liquidity {
    return Err(format!(
      "expected IOC BUY on liquid market {} to open a position, but order status was {} and position remained flat",
      target_market.name().as_str(),
      order_state.status().as_str()
    ));
  } else {
    if !matches!(
      order_state.status(),
      OrderStatus::Expired | OrderStatus::Cancelled | OrderStatus::Rejected
    ) {
      return Err(format!(
        "unexpected IOC probe status {} on empty book {}",
        order_state.status().as_str(),
        target_market.name().as_str()
      ));
    }
    eprintln!(
      "tier2_testnet_pay_a_little_strict_serde: OK (empty-book IOC probe settled as {} on {})",
      order_state.status().as_str(),
      target_market.name().as_str()
    );
  }

  Ok(())
}

#[test]
#[ignore = "executes balance-gated (>= 100 USDC) smallest-size IOC open and reduce-only close round-trip"]
fn tier2_testnet_pay_a_little_strict_serde() {
  let api_key = testnet_api_key();
  let client = http_client(Network::Testnet).with_api_key(api_key);
  run_pay_a_little_ioc_roundtrip(&client).expect("tier2_testnet_pay_a_little_strict_serde");
}
