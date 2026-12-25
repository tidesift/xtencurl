//! Offline regression tests verifying sanitized real Extended REST and WebSocket v2 responses
//! decode cleanly under both `serde` and `strict-serde`.

#![cfg(all(feature = "std", feature = "serde"))]

use xtencurl::{
  proto::{
    Endpoints, HttpOperation, Network,
    http::builder::GetBuilderDashboard,
    ws::{L2BookState, WsV2InboundFrame, WsV2PushMessage, decode_ws_v2_frame},
  },
  types::WsV2EventType,
};

#[test]
fn live_builder_dashboard_fixture_decodes_and_needs_no_auth() {
  let endpoints = Endpoints::official(Network::Mainnet);
  let encoded = GetBuilderDashboard
    .encode_request_for(&endpoints, None)
    .expect("GetBuilderDashboard encodes without an API key");
  assert_eq!(encoded.path_and_query(), "/api/v1/info/builder/dashboard");
  assert_eq!(encoded.api_key(), None);

  let dashboard = GetBuilderDashboard
    .decode_response(200, include_bytes!("fixtures/builder_dashboard_live.json"))
    .expect("decode live builder dashboard fixture");
  assert_eq!(dashboard.total().len(), 2);
  assert_eq!(dashboard.day().len(), 1);
  assert_eq!(dashboard.week().len(), 1);
  assert_eq!(dashboard.month().len(), 1);
  assert_eq!(dashboard.daily().len(), 1);
  assert_eq!(dashboard.daily()[0].date(), "2026-12-22");
}

#[test]
fn live_ws_v2_public_push_fixtures_decode_under_strict_serde() {
  let raw = include_str!("fixtures/ws_v2_public_pushes_live.jsonl");
  let mut book = L2BookState::new("BTC-USD");
  let mut saw_mark = false;
  let mut saw_index = false;
  let mut saw_snapshot = false;
  let mut saw_delta = false;
  let mut saw_trades = false;
  let mut saw_candles = false;
  let mut saw_funding = false;

  for (idx, line) in raw.lines().filter(|l| !l.trim().is_empty()).enumerate() {
    let frame = decode_ws_v2_frame(line)
      .unwrap_or_else(|err| panic!("failed to decode live WS v2 fixture line {idx}: {err}"));
    let WsV2InboundFrame::Push(push) = frame else {
      panic!("expected push frame at line {idx}");
    };
    assert_eq!(push.seq(), idx as u64);
    match &*push {
      WsV2PushMessage::MarkPrice(env) => {
        assert_eq!(env.event_type(), &WsV2EventType::PricesMark);
        assert_eq!(env.event_type().as_str(), "PRICES.MP");
        assert!(!env.data().expect("mark price payload").price().is_zero());
        saw_mark = true;
      }
      WsV2PushMessage::IndexPrice(env) => {
        assert_eq!(env.event_type(), &WsV2EventType::PricesIndex);
        assert_eq!(env.event_type().as_str(), "PRICES.IP");
        assert!(!env.data().expect("index price payload").price().is_zero());
        saw_index = true;
      }
      WsV2PushMessage::OrderbookSnapshot(env) => {
        book
          .apply_ws_v2_push(env)
          .expect("apply live WS v2 snapshot");
        saw_snapshot = true;
      }
      WsV2PushMessage::OrderbookDelta(env) => {
        book.apply_ws_v2_push(env).expect("apply live WS v2 delta");
        saw_delta = true;
      }
      WsV2PushMessage::Trades(env) => {
        assert_eq!(env.data().expect("trades payload").len(), 1);
        saw_trades = true;
      }
      WsV2PushMessage::Candles(env) => {
        assert_eq!(env.data().expect("candles payload").len(), 1);
        saw_candles = true;
      }
      WsV2PushMessage::FundingRates(env) => {
        assert_eq!(env.data().expect("funding payload").len(), 1);
        saw_funding = true;
      }
      other => panic!("unexpected live WS v2 fixture variant at line {idx}: {other:?}"),
    }
  }

  assert!(saw_mark, "missing PRICES.MP fixture");
  assert!(saw_index, "missing PRICES.IP fixture");
  assert!(saw_snapshot, "missing ORDERBOOKS.SNAPSHOT fixture");
  assert!(saw_delta, "missing ORDERBOOKS.DELTA fixture");
  assert!(saw_trades, "missing TRADES fixture");
  assert!(saw_candles, "missing CANDLES fixture");
  assert!(saw_funding, "missing FUNDING_RATES fixture");
  assert!(book.has_snapshot());
  assert_eq!(book.bid_len(), 2);
  assert_eq!(book.ask_len(), 1);
}
