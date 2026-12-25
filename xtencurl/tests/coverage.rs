#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{collections::VecDeque, sync::Mutex};

#[cfg(any(feature = "ureq", feature = "reqwest"))]
use xtencurl::transport::HttpClientOptions;
use xtencurl::{
  http::{AsyncHttpClient, SyncHttpClient, build_raw_request},
  proto::{
    ApiKey, DefaultJsonCodec, EncodedBody, EncodedRequest, EndpointOptions, Endpoints, HttpMethod,
    Network, RateLimitBucket, USER_AGENT_HEADER, X_API_KEY_HEADER,
    http::{account::UpdateLeverage, info::GetOrderBook},
    ws::{WsHandshakeRequest, WsSessionConfig, WsV1AccountEvent, WsV1Event, WsV2Event},
  },
  transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsConnectOptions, WsFrame,
    http_types::{HeaderMap, StatusCode, Version},
  },
  types::{
    Decimal, Empty, MarketName, Utf8Bytes,
    rest::account::LeverageSetting,
    ws::{
      v1::{WsOrderBookData, WsV1OrderbooksStream, WsV1Stream},
      v2::{WsV2MarketSelector, WsV2SubscribeParams},
    },
  },
  ws::{
    AsyncWsV1Client, AsyncWsV2Client, SyncWsV1Client, SyncWsV2Client, WsClientOptions,
    build_connect_options,
  },
};

fn block_on<F: Future>(fut: F) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = Box::pin(fut);
  loop {
    match Pin::as_mut(&mut fut).poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => std::thread::yield_now(),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MockErr(&'static str);

impl fmt::Display for MockErr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0)
  }
}

impl std::error::Error for MockErr {}

#[derive(Debug)]
struct MockHttp {
  requests: Mutex<Vec<RawHttpRequest>>,
  responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
}

impl MockHttp {
  fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
    Self {
      requests: Mutex::new(Vec::new()),
      responses: Mutex::new(responses.into()),
    }
  }
}

impl SyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    self.requests.lock().unwrap().push(request);
    self
      .responses
      .lock()
      .unwrap()
      .pop_front()
      .unwrap_or(Err(MockErr("no mock response")))
  }
}

impl AsyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    let res = SyncHttpTransport::send(self, request);
    Box::pin(async move { res })
  }
}

fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    HeaderMap::new(),
    body.to_vec(),
  )
}

#[derive(Debug)]
struct MockWs {
  sent: Vec<WsFrame>,
  inbound: VecDeque<Result<Option<WsFrame>, MockErr>>,
  fail_send: bool,
  fail_close: bool,
  closed: bool,
}

impl MockWs {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      sent: Vec::new(),
      inbound: inbound.into(),
      fail_send: false,
      fail_close: false,
      closed: false,
    }
  }
}

impl SyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    if self.fail_send {
      return Err(MockErr("send failed"));
    }
    self.sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.inbound.pop_front().unwrap_or(Ok(Some(WsFrame::Close)))
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    if self.fail_close {
      return Err(MockErr("close failed"));
    }
    self.closed = true;
    Ok(())
  }
}

impl AsyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { res })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    let res = self.inbound.pop_front().unwrap_or(Ok(None));
    Box::pin(async move { res })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::close(self);
    Box::pin(async move { res })
  }
}

#[derive(Debug)]
struct MockWsConnector {
  fail_connect: bool,
  seen_api_key: Mutex<Option<String>>,
  inbound: Mutex<Vec<Result<Option<WsFrame>, MockErr>>>,
}

impl MockWsConnector {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      fail_connect: false,
      seen_api_key: Mutex::new(None),
      inbound: Mutex::new(inbound),
    }
  }

  fn failing() -> Self {
    Self {
      fail_connect: true,
      seen_api_key: Mutex::new(None),
      inbound: Mutex::new(Vec::new()),
    }
  }
}

impl SyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect(
    &self,
    options: &ResolvedWsConnectOptions,
  ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
    if self.fail_connect {
      return Err(MockErr("connect failed"));
    }
    *self.seen_api_key.lock().unwrap() = options
      .default_headers()
      .get(X_API_KEY_HEADER)
      .and_then(|v| v.to_str().ok())
      .map(str::to_owned);
    let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
    Ok(MockWs::new(frames))
  }
}

impl AsyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>> {
    let res = SyncWsConnector::connect(self, options);
    Box::pin(async move { res })
  }
}

#[test]
fn http_clients_sync_async_accessors_codecs_and_errors() {
  let ep = Endpoints::official(Network::Mainnet);
  let key = ApiKey::try_new("http-secret").unwrap();
  let encoded = EncodedRequest::new(
    HttpMethod::Post,
    "/api/v1/user/order",
    EncodedBody::Json(b"{}".to_vec()),
    1,
    RateLimitBucket::General,
  )
  .with_api_key(&key);
  let raw = build_raw_request(&ep, encoded).unwrap();
  assert!(raw.headers().contains_key(USER_AGENT_HEADER));
  assert!(raw.headers().contains_key(X_API_KEY_HEADER));

  let ob_json = br#"{"status":"OK","data":{"market":"BTC-USD","bid":[{"qty":"1","price":"90000"}],"ask":[{"qty":"2","price":"90001"}]}}"#;
  let bad_opts = EndpointOptions::official(Network::Mainnet).with_rest_base_url("ftp://bad");
  assert!(SyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());
  assert!(AsyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());

  // SyncHttpClient full surface.
  let mut sync_client = SyncHttpClient::from_endpoint_options(
    &EndpointOptions::official(Network::Testnet),
    MockHttp::new(vec![
      Ok(raw_response(200, ob_json)),
      Ok(raw_response(200, b"not-json")),
      Ok(raw_response(204, b"")),
    ]),
  )
  .unwrap()
  .with_api_key(key.clone())
  .with_opt_api_key(Some(key.clone()));
  assert_eq!(sync_client.endpoints().network(), Network::Testnet);
  assert_eq!(sync_client.api_key(), Some(&key));
  let _ = sync_client.transport_mut();

  let ob_resp = sync_client
    .execute_with_codec(&GetOrderBook::new("BTC-USD"), &DefaultJsonCodec::default())
    .unwrap();
  assert_eq!(ob_resp.status(), StatusCode::OK);
  let ob = ob_resp.into_body();
  assert_eq!(ob.market().as_str(), "BTC-USD");
  let dec_err = sync_client
    .execute(&GetOrderBook::new("BTC-USD"))
    .unwrap_err();
  assert!(dec_err.is_decode());
  assert!(!dec_err.to_string().is_empty());

  let lev = UpdateLeverage::new(LeverageSetting::new(
    MarketName::from("BTC-USD"),
    Decimal::from(5_u32),
  ));
  let lev_resp = sync_client.execute(&lev).unwrap();
  assert_eq!(lev_resp.status(), StatusCode::NO_CONTENT);
  assert_eq!(lev_resp.into_body(), Empty);
  let inner_sync = sync_client.into_transport();
  assert_eq!(inner_sync.requests.lock().unwrap().len(), 3);

  // AsyncHttpClient full surface.
  let mut async_client = AsyncHttpClient::new(
    Endpoints::official(Network::Mainnet),
    MockHttp::new(vec![
      Ok(raw_response(200, ob_json)),
      Err(MockErr("timeout")),
      Ok(raw_response(500, b"boom")),
    ]),
  )
  .with_opt_api_key(Some(key.clone()));
  assert_eq!(async_client.endpoints().network(), Network::Mainnet);
  assert_eq!(async_client.api_key(), Some(&key));
  let _ = async_client.transport_mut();

  let ob2_resp = block_on(
    async_client.execute_with_codec(&GetOrderBook::new("BTC-USD"), &DefaultJsonCodec::default()),
  )
  .unwrap();
  assert_eq!(ob2_resp.status(), StatusCode::OK);
  let ob2 = ob2_resp.into_body();
  assert_eq!(ob2.bid().len(), 1);
  assert!(
    block_on(async_client.execute(&GetOrderBook::new("BTC-USD")))
      .unwrap_err()
      .is_transport()
  );
  let async_dec_err = block_on(async_client.execute(&GetOrderBook::new("BTC-USD"))).unwrap_err();
  assert!(async_dec_err.is_decode());
  assert!(async_dec_err.to_string().contains("HTTP 500"));
  let inner_async = async_client.into_transport();
  assert_eq!(inner_async.requests.lock().unwrap().len(), 3);

  #[cfg(feature = "ureq")]
  {
    let u = xtencurl::UreqHttpClient::testnet();
    assert_eq!(u.endpoints().network(), Network::Testnet);
    let u_err =
      xtencurl::UreqHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(u_err.is_endpoint_config());
  }
  #[cfg(feature = "reqwest")]
  {
    let r = xtencurl::ReqwestHttpClient::mainnet();
    assert_eq!(r.endpoints().network(), Network::Mainnet);
    let r_err =
      xtencurl::ReqwestHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(r_err.is_endpoint_config());
  }
}

#[test]
fn ws_client_options_and_v2_sync_async_complete_frame_coverage() {
  let key = ApiKey::try_new("ws-secret").unwrap();
  let zero_cfg = WsSessionConfig::new(0, 0, 0, 120, 16);
  let opts = WsClientOptions::default()
    .with_endpoints(EndpointOptions::official(Network::Testnet))
    .with_connect_options(WsConnectOptions::new(Network::Testnet.ws_v2_rpc_url()))
    .with_session_config(zero_cfg)
    .with_api_key(key.clone());
  assert_eq!(opts.endpoints().network(), Network::Testnet);
  assert_eq!(opts.session_config(), zero_cfg);
  assert_eq!(opts.api_key(), Some(&key));
  assert_eq!(
    opts.connect_options(),
    &WsConnectOptions::new(Network::Testnet.ws_v2_rpc_url())
  );
  assert_eq!(
    WsClientOptions::testnet().endpoints().network(),
    Network::Testnet
  );

  let hs_with_key = WsHandshakeRequest::new(
    Network::Mainnet.ws_v2_rpc_url().to_owned(),
    Utf8Bytes::copy_from_str("ua/1"),
    Some(key.to_utf8_bytes()),
  );
  let resolved = build_connect_options(&hs_with_key, opts.connect_options()).unwrap();
  assert!(resolved.default_headers().contains_key(X_API_KEY_HEADER));

  // Connect errors (bad endpoint + transport connect error).
  let bad_opts = WsClientOptions::mainnet()
    .with_endpoints(EndpointOptions::official(Network::Mainnet).with_ws_v2_rpc_url("http://bad"));
  assert!(
    SyncWsV2Client::connect(&MockWsConnector::new(vec![]), &bad_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    SyncWsV2Client::connect(&MockWsConnector::failing(), &opts)
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(AsyncWsV2Client::connect(
      &MockWsConnector::new(vec![]),
      &bad_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    block_on(AsyncWsV2Client::connect(&MockWsConnector::failing(), &opts))
      .unwrap_err()
      .is_transport()
  );

  // SyncWsV2Client: Text, Binary (valid & invalid UTF-8), Ping, Pong, None timeout, buffered event, Close, errors.
  let price_frame = r#"{"type":"PRICES.MARK","data":{"m":"BTC-USD","p":"90000","ts":1},"ts":1,"seq":5,"subscription":"prices.mark.BTC-USD"}"#;
  let unsub_ack = r#"{"jsonrpc":"2.0","id":"2","result":{"method":"unsubscribe","status":"OK","subscription":"trades.BTC-USD"}}"#;
  let sync_conn = MockWsConnector::new(vec![
    Ok(None),                            // timeout with (Some, None) -> Ok(None)
    Ok(Some(WsFrame::Pong(vec![1]))),    // Pong ignored, loops to next frame
    Ok(Some(WsFrame::Ping(vec![2, 3]))), // Ping -> Pong sent, loops
    Ok(Some(WsFrame::Binary(price_frame.as_bytes().to_vec()))), // Binary valid UTF-8 -> Gap + Push queued!
    Ok(Some(WsFrame::Text(unsub_ack.to_owned()))),              // Text -> Unsubscribed
    Ok(Some(WsFrame::Binary(vec![0xff, 0xfe]))),                // Invalid UTF-8 -> Decode err
    Err(MockErr("read boom")),                                  // Transport error
    Ok(Some(WsFrame::Close)),                                   // Close -> Closed
  ]);
  let mut sync_v2 = SyncWsV2Client::connect(&sync_conn, &opts).unwrap();
  assert_eq!(sync_v2.endpoints().network(), Network::Testnet);
  assert_eq!(sync_v2.next_timeout_delay(), None); // zero_cfg disables timeouts
  assert_eq!(sync_v2.session().desired_subscription_count(), 0);
  let _ = sync_v2.session_mut();

  let sub_topic = sync_v2
    .subscribe(WsV2SubscribeParams::Trades(
      WsV2MarketSelector::new().with_market(MarketName::from("BTC-USD")),
    ))
    .unwrap();
  assert!(sync_v2.unsubscribe(sub_topic.as_str()).unwrap());
  assert!(sync_v2.request_list_subscriptions().unwrap().is_some());
  assert!(sync_v2.request_ping().unwrap().is_some());

  // Timeout returns Ok(None).
  assert!(
    sync_v2
      .next_event(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  // Binary price frame with seq=5 produces SequenceGap THEN Push (exercising self.events queue!).
  let ev_gap = sync_v2.next_event(None).unwrap().unwrap();
  assert!(ev_gap.is_sequence_gap());
  assert!(
    sync_v2
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![2, 3]))
  );
  let ev_push = sync_v2.next_event(None).unwrap().unwrap();
  assert!(ev_push.is_push());

  let ev_unsub = sync_v2.next_event(None).unwrap().unwrap();
  assert!(matches!(ev_unsub, WsV2Event::Unsubscribed(_)));

  assert!(sync_v2.next_event(None).unwrap_err().is_decode());
  assert!(sync_v2.next_event(None).unwrap_err().is_transport());
  assert!(sync_v2.next_event(None).unwrap_err().is_closed());

  // Also test (Some, Some) and (None, Some) effective_timeout arms & send/close errors.
  let timed_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut timed_v2 = SyncWsV2Client::connect(&timed_conn, &WsClientOptions::mainnet()).unwrap();
  assert!(timed_v2.next_timeout_delay().is_some());
  assert!(
    timed_v2
      .next_event(Some(Duration::from_secs(60)))
      .unwrap()
      .is_none()
  );
  assert!(timed_v2.next_event(None).unwrap().is_none());
  timed_v2.transport_mut().fail_send = true;
  assert!(
    timed_v2
      .request_list_subscriptions()
      .unwrap_err()
      .is_transport()
  );
  timed_v2.transport_mut().fail_close = true;
  assert!(timed_v2.close().unwrap_err().is_transport());
  let _ = timed_v2.into_transport();

  // AsyncWsV2Client complete frame & method coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![7]))),
    Ok(Some(WsFrame::Binary(price_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async read boom")),
    Ok(None), // EOF -> Closed
  ]);
  let mut async_v2 = block_on(AsyncWsV2Client::connect(
    &async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(async_v2.endpoints().network(), Network::Mainnet);
  assert!(async_v2.next_timeout_delay().is_some());
  assert_eq!(async_v2.session().desired_subscription_count(), 0);
  let _ = async_v2.session_mut();
  let _ = async_v2.transport_mut();

  let t = block_on(async_v2.subscribe(WsV2SubscribeParams::Trades(
    WsV2MarketSelector::new().with_market(MarketName::from("BTC-USD")),
  )))
  .unwrap();
  assert!(block_on(async_v2.unsubscribe(t.as_str())).unwrap());
  assert!(
    block_on(async_v2.request_list_subscriptions())
      .unwrap()
      .is_some()
  );
  assert!(block_on(async_v2.request_ping()).unwrap().is_some());
  assert!(block_on(async_v2.tick_timeout()).unwrap().is_none());

  let a_gap = block_on(async_v2.next_event()).unwrap();
  assert!(a_gap.is_sequence_gap());
  assert!(async_v2.transport().sent.contains(&WsFrame::Pong(vec![7])));
  let a_push = block_on(async_v2.next_event()).unwrap();
  assert!(a_push.is_push());
  assert!(block_on(async_v2.next_event()).unwrap_err().is_decode());
  assert!(block_on(async_v2.next_event()).unwrap_err().is_transport());
  assert!(block_on(async_v2.next_event()).unwrap_err().is_closed());
  block_on(async_v2.close()).unwrap();
  assert!(async_v2.into_transport().closed);
}

#[test]
fn ws_v1_sync_and_async_public_and_account_complete_coverage() {
  let key = ApiKey::try_new("v1-secret").unwrap();
  let zero_cfg = WsSessionConfig::new(0, 0, 0, 120, 16);
  let pub_stream = WsV1Stream::Orderbooks(WsV1OrderbooksStream::new());
  let ob_frame = r#"{"type":"DELTA","data":{"t":"DELTA","m":"BTC-USD","b":[{"q":"1","p":"90000"}],"a":[]},"ts":1,"seq":1}"#;
  let acct_frame = r#"{"type":"DEPOSIT","data":{"id":"d1","accountId":42,"asset":"USD","amount":"10","status":"PROCESSED","timestamp":1},"ts":1,"seq":1}"#;

  // Private /account without API key fails with EncodeError::MissingApiKey.
  let no_key_opts = WsClientOptions::mainnet();
  assert!(
    SyncWsV1Client::connect(
      &MockWsConnector::new(vec![]),
      WsV1Stream::Account,
      &no_key_opts
    )
    .unwrap_err()
    .is_encode()
  );
  assert!(
    block_on(AsyncWsV1Client::connect(
      &MockWsConnector::new(vec![]),
      WsV1Stream::Account,
      &no_key_opts,
    ))
    .unwrap_err()
    .is_encode()
  );

  // SyncWsV1Client public: Pong, Ping, Binary (valid & invalid), None timeout, Transport err, Close.
  let sync_pub_conn = MockWsConnector::new(vec![
    Ok(None),
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![4]))),
    Ok(Some(WsFrame::Binary(ob_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("v1 read fail")),
    Ok(Some(WsFrame::Close)),
  ]);
  let zero_opts = WsClientOptions::mainnet().with_session_config(zero_cfg);
  let mut sync_pub =
    SyncWsV1Client::connect(&sync_pub_conn, pub_stream.clone(), &zero_opts).unwrap();
  assert_eq!(sync_pub.endpoints().network(), Network::Mainnet);
  assert_eq!(sync_pub.next_timeout_delay(), None);
  assert_eq!(sync_pub.session().expected_seq(), 1);
  let _ = sync_pub.session_mut();
  let _ = sync_pub.transport_mut();

  assert!(
    sync_pub
      .next_events::<WsOrderBookData>(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  let evs = sync_pub
    .next_events::<WsOrderBookData>(None)
    .unwrap()
    .unwrap();
  assert!(matches!(evs[0], WsV1Event::Message(_)));
  assert!(sync_pub.transport().sent.contains(&WsFrame::Pong(vec![4])));
  assert!(
    sync_pub
      .next_events::<WsOrderBookData>(None)
      .unwrap_err()
      .is_decode()
  );
  assert!(
    sync_pub
      .next_events::<WsOrderBookData>(None)
      .unwrap_err()
      .is_transport()
  );
  assert!(
    sync_pub
      .next_events::<WsOrderBookData>(None)
      .unwrap_err()
      .is_closed()
  );
  sync_pub.close().unwrap();
  assert!(sync_pub.into_transport().closed);

  // SyncWsV1Client private /account: Text, Binary (valid & invalid), Ping, Pong, None timeout, Close.
  let acct_opts = WsClientOptions::mainnet().with_api_key(key.clone());
  let sync_acct_conn = MockWsConnector::new(vec![
    Ok(None),
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![5]))),
    Ok(Some(WsFrame::Text(acct_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(acct_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Ok(Some(WsFrame::Close)),
  ]);
  let mut sync_acct =
    SyncWsV1Client::connect(&sync_acct_conn, WsV1Stream::Account, &acct_opts).unwrap();
  assert_eq!(
    sync_acct_conn.seen_api_key.lock().unwrap().as_deref(),
    Some("v1-secret")
  );
  assert!(sync_acct.next_timeout_delay().is_some());
  assert!(
    sync_acct
      .next_account_events(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  let a1 = sync_acct.next_account_events(None).unwrap().unwrap();
  assert!(matches!(a1[0], WsV1AccountEvent::Message(_)));
  assert!(sync_acct.transport().sent.contains(&WsFrame::Pong(vec![5])));
  let a2 = sync_acct.next_account_events(None).unwrap().unwrap();
  assert_eq!(a2.len(), 2); // seq=1 repeated -> SequenceGap + Message
  assert!(sync_acct.next_account_events(None).unwrap_err().is_decode());
  assert!(sync_acct.next_account_events(None).unwrap_err().is_closed());

  // AsyncWsV1Client public: Pong, Ping, Binary (valid & invalid), EOF/Close.
  let async_pub_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![6]))),
    Ok(Some(WsFrame::Binary(ob_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Ok(None),
  ]);
  let mut async_pub = block_on(AsyncWsV1Client::connect(
    &async_pub_conn,
    pub_stream,
    &acct_opts,
  ))
  .unwrap();
  assert_eq!(async_pub.endpoints().network(), Network::Mainnet);
  assert!(async_pub.next_timeout_delay().is_some());
  assert_eq!(async_pub.session().expected_seq(), 1);
  let _ = async_pub.session_mut();
  let _ = async_pub.transport_mut();
  assert!(!async_pub.check_silence_timeout());

  let ae = block_on(async_pub.next_events::<WsOrderBookData>()).unwrap();
  assert!(matches!(ae[0], WsV1Event::Message(_)));
  assert!(async_pub.transport().sent.contains(&WsFrame::Pong(vec![6])));
  assert!(
    block_on(async_pub.next_events::<WsOrderBookData>())
      .unwrap_err()
      .is_decode()
  );
  assert!(
    block_on(async_pub.next_events::<WsOrderBookData>())
      .unwrap_err()
      .is_closed()
  );
  block_on(async_pub.close()).unwrap();
  assert!(async_pub.into_transport().closed);

  // AsyncWsV1Client private /account: Pong, Ping, Text, Binary (valid & invalid), Close.
  let async_acct_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![8]))),
    Ok(Some(WsFrame::Text(acct_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(acct_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Ok(Some(WsFrame::Close)),
  ]);
  let mut async_acct = block_on(AsyncWsV1Client::connect(
    &async_acct_conn,
    WsV1Stream::Account,
    &acct_opts,
  ))
  .unwrap();
  let aa1 = block_on(async_acct.next_account_events()).unwrap();
  assert!(matches!(aa1[0], WsV1AccountEvent::Message(_)));
  assert!(
    async_acct
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![8]))
  );
  let aa2 = block_on(async_acct.next_account_events()).unwrap();
  assert_eq!(aa2.len(), 2);
  assert!(
    block_on(async_acct.next_account_events())
      .unwrap_err()
      .is_decode()
  );
  assert!(
    block_on(async_acct.next_account_events())
      .unwrap_err()
      .is_closed()
  );
}
