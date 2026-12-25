use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod transport_tests {
  use core::{
    error::Error as _,
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{
      HeaderMap, HeaderName, HeaderValue, StatusCode, Version,
      header::{CONTENT_TYPE, RETRY_AFTER, SET_COOKIE},
    },
  };
  use xtencurl_proto::{
    ApiKey, DecodeError, DefaultJsonCodec, EndpointOptions, HttpMethod, HttpOperation, Network,
    USER_AGENT_HEADER, X_API_KEY_HEADER,
    http::{account::UpdateLeverage, info::GetOrderBook},
    ws::{WsV1Event, WsV2Event, WsV2PushMessage},
  };
  use xtencurl_types::{
    Decimal, Empty, ErrorCode, MarketName, WsV2BookDepth,
    rest::account::LeverageSetting,
    ws::{
      v1::{WsOrderBookData, WsV1OrderbooksStream, WsV1Stream},
      v2::{WsV2OrderbooksSelector, WsV2SubscribeParams},
    },
  };

  use crate::{
    http::{AsyncHttpClient, HttpClientError, SyncHttpClient},
    ws::{AsyncWsV1Client, AsyncWsV2Client, SyncWsV1Client, SyncWsV2Client, WsClientOptions},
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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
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

  fn raw_response_with_headers(
    status: StatusCode,
    version: Version,
    headers: HeaderMap,
    body: &[u8],
  ) -> RawHttpResponse {
    RawHttpResponse::new(status, version, headers, body.to_vec())
  }

  #[test]
  fn sync_and_async_http_clients_attach_user_agent_and_redacted_api_key() {
    let ob_body = br#"{"status":"OK","data":{"market":"BTC-USD","bid":[{"qty":"2.0","price":"92400.0"}],"ask":[{"qty":"1.5","price":"92401.0"}]}}"#;
    let mock = MockHttp::new(vec![
      Ok(raw_response(200, ob_body)),
      Err(MockErr("connection refused")),
    ]);
    let client = SyncHttpClient::official(Network::Mainnet, mock);
    let resp = client.execute(&GetOrderBook::new("BTC-USD")).unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let book = resp.into_body();
    assert_eq!(book.market().as_str(), "BTC-USD");
    assert_eq!(book.bid().len(), 1);

    let err = client.execute(&GetOrderBook::new("BTC-USD")).unwrap_err();
    assert!(err.is_transport());

    let reqs = client.transport().take_requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].method(), HttpMethod::Get);
    assert!(reqs[0].headers().contains_key(USER_AGENT_HEADER));
    assert!(!reqs[0].headers().contains_key(X_API_KEY_HEADER));

    // Authenticated PATCH over AsyncHttpClient checks X-Api-Key redaction and missing-key guard.
    let unauth_client = AsyncHttpClient::official(Network::Testnet, MockHttp::new(vec![]));
    let lev_op = UpdateLeverage::new(LeverageSetting::new(
      MarketName::from("BTC-USD"),
      Decimal::from(10u32),
    ));
    let missing_err = block_on(unauth_client.execute(&lev_op)).unwrap_err();
    assert!(missing_err.is_encode());

    let custom_ep = EndpointOptions::official(Network::Testnet)
      .with_rest_base_url("https://xten.example")
      .with_user_agent("xtencurl-test/1.0");
    let api_key = ApiKey::try_new("xten-secret-key").unwrap();
    let auth_client = AsyncHttpClient::from_endpoint_options(
      &custom_ep,
      MockHttp::new(vec![Ok(raw_response(204, b""))]),
    )
    .unwrap()
    .with_api_key(api_key);
    let lev_resp = block_on(auth_client.execute(&lev_op)).unwrap();
    assert_eq!(lev_resp.status(), StatusCode::NO_CONTENT);
    assert_eq!(lev_resp.into_body(), Empty);

    let reqs = auth_client.transport().take_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].method(), HttpMethod::Patch);
    assert_eq!(reqs[0].url(), "https://xten.example/api/v1/user/leverage");
    assert_eq!(
      reqs[0]
        .headers()
        .get(USER_AGENT_HEADER)
        .unwrap()
        .to_str()
        .unwrap(),
      "xtencurl-test/1.0"
    );
    let key_hdr = reqs[0].headers().get(X_API_KEY_HEADER).unwrap();
    assert_eq!(key_hdr.to_str().unwrap(), "xten-secret-key");
    assert!(key_hdr.is_sensitive());
    assert!(!format!("{:?}", reqs[0]).contains("xten-secret-key"));
  }

  #[test]
  fn http_clients_preserve_429_retry_after_and_error_code_sync_and_async() {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(RETRY_AFTER, HeaderValue::from_static("30"));
    headers.insert(
      HeaderName::from_static("x-request-id"),
      HeaderValue::from_static("req-429-xten"),
    );
    let body = br#"{"status":"ERROR","error":{"code":1950,"message":"System overloaded"}}"#;

    let assert_429 = |err: HttpClientError<MockErr>| {
      assert!(err.is_decode());
      let display = err.to_string();
      assert!(
        display.contains("HTTP 429"),
        "unexpected Display: {display}"
      );
      let source = err
        .source()
        .expect("HttpClientError::Decode must expose FailedResponse as source");
      assert!(
        source.source().is_some(),
        "FailedResponse must expose DecodeError as source"
      );

      let HttpClientError::Decode(failed) = err else {
        panic!("expected HttpClientError::Decode, got {err:?}");
      };
      let _: &crate::FailedResponse<DecodeError> = &failed;
      let _: &crate::http::FailedResponse<DecodeError> = &failed;
      let _: &crate::transport::FailedResponse<DecodeError> = &failed;

      assert_eq!(failed.response().status(), StatusCode::TOO_MANY_REQUESTS);
      assert_eq!(failed.response().status_code(), 429);
      assert_eq!(
        failed.response().retry_after(),
        Some(Duration::from_secs(30))
      );
      assert_eq!(failed.response().retry_after_secs(), Some(30));
      assert_eq!(
        failed.response().headers().get(CONTENT_TYPE).unwrap(),
        "application/json"
      );
      assert_eq!(
        failed.response().headers().get("x-request-id").unwrap(),
        "req-429-xten"
      );
      assert_eq!(failed.response().body(), body.as_slice());
      assert_eq!(
        failed.error().error_code(),
        Some(ErrorCode::SYSTEM_OVERLOADED)
      );
      assert!(failed.error().is_rate_limited());
      assert_eq!(
        failed.error().api_error().unwrap().message(),
        "System overloaded"
      );
    };

    let make_resp = || {
      raw_response_with_headers(
        StatusCode::TOO_MANY_REQUESTS,
        Version::HTTP_11,
        headers.clone(),
        body,
      )
    };

    let sync_client = SyncHttpClient::official(
      Network::Mainnet,
      MockHttp::new(vec![Ok(make_resp()), Ok(make_resp())]),
    );
    assert_429(
      sync_client
        .execute(&GetOrderBook::new("BTC-USD"))
        .unwrap_err(),
    );
    assert_429(
      sync_client
        .execute_with_codec(&GetOrderBook::new("BTC-USD"), &DefaultJsonCodec::default())
        .unwrap_err(),
    );

    let async_client = AsyncHttpClient::official(
      Network::Mainnet,
      MockHttp::new(vec![Ok(make_resp()), Ok(make_resp())]),
    );
    assert_429(block_on(async_client.execute(&GetOrderBook::new("BTC-USD"))).unwrap_err());
    assert_429(
      block_on(
        async_client
          .execute_with_codec(&GetOrderBook::new("BTC-USD"), &DefaultJsonCodec::default()),
      )
      .unwrap_err(),
    );
  }

  #[test]
  fn http_clients_preserve_html_pages_on_202_200_and_403_sync_and_async() {
    let mut headers_202 = HeaderMap::new();
    headers_202.insert(
      CONTENT_TYPE,
      HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers_202.insert(
      HeaderName::from_static("x-amzn-waf-action"),
      HeaderValue::from_static("challenge"),
    );
    let html_202 = b"<html><body>WAF challenge</body></html>";

    let mut headers_200 = HeaderMap::new();
    headers_200.insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
    headers_200.insert(
      HeaderName::from_static("cf-ray"),
      HeaderValue::from_static("9a00000000000001-SIN"),
    );
    headers_200.insert(
      SET_COOKIE,
      HeaderValue::from_static("session=secret-cookie-200; HttpOnly"),
    );
    let html_200 = b"<html><body>Extended maintenance</body></html>";

    let mut headers_403 = HeaderMap::new();
    headers_403.insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
    headers_403.insert(
      HeaderName::from_static("cf-ray"),
      HeaderValue::from_static("9a00000000000002-SIN"),
    );
    headers_403.insert(
      SET_COOKIE,
      HeaderValue::from_static("__cf_bm=secret-cookie-403; HttpOnly"),
    );
    let html_403 = b"<html><body>403 Forbidden</body></html>";

    let assert_202 = |err: HttpClientError<MockErr>| {
      let HttpClientError::Decode(failed) = err else {
        panic!("expected HttpClientError::Decode, got {err:?}");
      };
      assert!(matches!(failed.error(), DecodeError::Json(_)));
      assert_eq!(failed.response().status(), StatusCode::ACCEPTED);
      assert_eq!(failed.response().status_code(), 202);
      assert_eq!(
        failed.response().headers().get(CONTENT_TYPE).unwrap(),
        "text/html; charset=utf-8"
      );
      assert_eq!(
        failed
          .response()
          .headers()
          .get("x-amzn-waf-action")
          .unwrap(),
        "challenge"
      );
      assert_eq!(failed.response().body(), html_202.as_slice());
    };

    let assert_200 = |err: HttpClientError<MockErr>| {
      let dbg = format!("{err:?}");
      assert!(!dbg.contains("Extended maintenance"));
      assert!(!dbg.contains("secret-cookie-200"));
      let HttpClientError::Decode(failed) = err else {
        panic!("expected HttpClientError::Decode, got {err:?}");
      };
      assert!(matches!(failed.error(), DecodeError::Json(_)));
      assert_eq!(failed.response().status(), StatusCode::OK);
      assert_eq!(failed.response().status_code(), 200);
      assert_eq!(
        failed.response().headers().get(CONTENT_TYPE).unwrap(),
        "text/html"
      );
      assert_eq!(
        failed.response().headers().get("cf-ray").unwrap(),
        "9a00000000000001-SIN"
      );
      assert_eq!(failed.response().body(), html_200.as_slice());
    };

    let assert_403 = |err: HttpClientError<MockErr>| {
      let dbg = format!("{err:?}");
      assert!(!dbg.contains("secret-cookie-403"));
      let HttpClientError::Decode(failed) = err else {
        panic!("expected HttpClientError::Decode, got {err:?}");
      };
      assert!(matches!(failed.error(), DecodeError::HttpStatus(h) if h.status() == 403));
      assert!(failed.error().is_auth_error());
      assert_eq!(failed.response().status(), StatusCode::FORBIDDEN);
      assert_eq!(failed.response().status_code(), 403);
      assert_eq!(
        failed.response().headers().get(CONTENT_TYPE).unwrap(),
        "text/html"
      );
      assert_eq!(
        failed.response().headers().get("cf-ray").unwrap(),
        "9a00000000000002-SIN"
      );
      assert_eq!(failed.response().body(), html_403.as_slice());
    };

    let make_batch = || {
      vec![
        Ok(raw_response_with_headers(
          StatusCode::ACCEPTED,
          Version::HTTP_11,
          headers_202.clone(),
          html_202,
        )),
        Ok(raw_response_with_headers(
          StatusCode::OK,
          Version::HTTP_11,
          headers_200.clone(),
          html_200,
        )),
        Ok(raw_response_with_headers(
          StatusCode::FORBIDDEN,
          Version::HTTP_11,
          headers_403.clone(),
          html_403,
        )),
      ]
    };

    let sync_client = SyncHttpClient::official(Network::Mainnet, MockHttp::new(make_batch()));
    assert_202(
      sync_client
        .execute(&GetOrderBook::new("BTC-USD"))
        .unwrap_err(),
    );
    assert_200(
      sync_client
        .execute(&GetOrderBook::new("BTC-USD"))
        .unwrap_err(),
    );
    assert_403(
      sync_client
        .execute(&GetOrderBook::new("BTC-USD"))
        .unwrap_err(),
    );

    let async_client = AsyncHttpClient::official(Network::Mainnet, MockHttp::new(make_batch()));
    assert_202(block_on(async_client.execute(&GetOrderBook::new("BTC-USD"))).unwrap_err());
    assert_200(block_on(async_client.execute(&GetOrderBook::new("BTC-USD"))).unwrap_err());
    assert_403(block_on(async_client.execute(&GetOrderBook::new("BTC-USD"))).unwrap_err());
  }

  #[test]
  fn http_clients_preserve_success_headers_and_send_encoded_sync_and_async() {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(
      HeaderName::from_static("cf-ray"),
      HeaderValue::from_static("9a00000000000003-EWR"),
    );
    headers.insert(
      HeaderName::from_static("x-request-id"),
      HeaderValue::from_static("xten-ok-42"),
    );
    let ob_body = br#"{"status":"OK","data":{"market":"BTC-USD","bid":[{"qty":"2.0","price":"92400.0"}],"ask":[{"qty":"1.5","price":"92401.0"}]}}"#;

    let make_resp =
      || raw_response_with_headers(StatusCode::OK, Version::HTTP_2, headers.clone(), ob_body);

    let assert_ok = |resp: tidecurl_transport::http_types::Response<
      xtencurl_types::rest::info::OrderBookSnapshot,
    >| {
      assert_eq!(resp.status(), StatusCode::OK);
      assert_eq!(resp.version(), Version::HTTP_2);
      assert_eq!(
        resp.headers().get(CONTENT_TYPE).unwrap(),
        "application/json"
      );
      assert_eq!(
        resp.headers().get("cf-ray").unwrap(),
        "9a00000000000003-EWR"
      );
      assert_eq!(resp.headers().get("x-request-id").unwrap(), "xten-ok-42");
      let book = resp.into_body();
      assert_eq!(book.market().as_str(), "BTC-USD");
      assert_eq!(book.bid().len(), 1);
      assert_eq!(book.ask().len(), 1);
    };

    let sync_client = SyncHttpClient::official(
      Network::Mainnet,
      MockHttp::new(vec![Ok(make_resp()), Ok(make_resp()), Ok(make_resp())]),
    );
    assert_ok(sync_client.execute(&GetOrderBook::new("BTC-USD")).unwrap());
    assert_ok(
      sync_client
        .execute_with_codec(&GetOrderBook::new("BTC-USD"), &DefaultJsonCodec::default())
        .unwrap(),
    );
    let encoded_sync = GetOrderBook::new("BTC-USD")
      .encode_request_for(sync_client.endpoints(), None)
      .unwrap();
    let raw_sync = sync_client.send_encoded(encoded_sync).unwrap();
    assert_eq!(raw_sync.status(), StatusCode::OK);
    assert_eq!(
      raw_sync.headers().get("x-request-id").unwrap(),
      "xten-ok-42"
    );
    assert_eq!(raw_sync.body(), ob_body.as_slice());

    let async_client = AsyncHttpClient::official(
      Network::Mainnet,
      MockHttp::new(vec![Ok(make_resp()), Ok(make_resp()), Ok(make_resp())]),
    );
    assert_ok(block_on(async_client.execute(&GetOrderBook::new("BTC-USD"))).unwrap());
    assert_ok(
      block_on(
        async_client
          .execute_with_codec(&GetOrderBook::new("BTC-USD"), &DefaultJsonCodec::default()),
      )
      .unwrap(),
    );
    let encoded_async = GetOrderBook::new("BTC-USD")
      .encode_request_for(async_client.endpoints(), None)
      .unwrap();
    let raw_async = block_on(async_client.send_encoded(encoded_async)).unwrap();
    assert_eq!(raw_async.status(), StatusCode::OK);
    assert_eq!(
      raw_async.headers().get("x-request-id").unwrap(),
      "xten-ok-42"
    );
    assert_eq!(raw_async.body(), ob_body.as_slice());
  }

  struct MockWs {
    sent: Vec<WsFrame>,
    inbound: VecDeque<Option<WsFrame>>,
    closed: bool,
  }

  impl MockWs {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        sent: Vec::new(),
        inbound: inbound.into(),
        closed: false,
      }
    }
  }

  impl SyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
      self.sent.push(frame);
      Ok(())
    }

    fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
      Ok(self.inbound.pop_front().unwrap_or(Some(WsFrame::Close)))
    }

    fn close(&mut self) -> Result<(), Self::Error> {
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
      let frame = self.inbound.pop_front().flatten();
      Box::pin(async move { Ok(frame) })
    }

    fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::close(self);
      Box::pin(async move { res })
    }
  }

  struct MockWsConnector {
    seen_url: Mutex<Option<String>>,
    seen_ua: Mutex<Option<String>>,
    inbound: Mutex<Vec<Option<WsFrame>>>,
  }

  impl MockWsConnector {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        seen_url: Mutex::new(None),
        seen_ua: Mutex::new(None),
        inbound: Mutex::new(inbound),
      }
    }
  }

  impl SyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect(
      &self,
      options: &ResolvedWsConnectOptions,
    ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
      *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
      *self.seen_ua.lock().unwrap() = options
        .default_headers()
        .get(USER_AGENT_HEADER)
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
    ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>>
    {
      let res = SyncWsConnector::connect(self, options);
      Box::pin(async move { res })
    }
  }

  #[test]
  fn sync_and_async_ws_v2_clients_subscribe_receive_pushes_and_reply_pings() {
    let options = WsClientOptions::mainnet().with_endpoints(
      EndpointOptions::official(Network::Mainnet).with_user_agent("xtencurl-ws-test/1.0"),
    );
    let connector = MockWsConnector::new(vec![
      Some(WsFrame::Ping(vec![9, 8])),
      Some(WsFrame::Text(
        r#"{"id":"1","result":{"method":"subscribe","status":"OK","subscription":"orderbooks.1.BTC-USD"},"jsonrpc":"2.0"}"#
          .to_owned(),
      )),
      Some(WsFrame::Text(
        r#"{"type":"FUNDING_RATES","data":{"m":"BTC-USD","f":"0.0000125","T":1797008400000},"ts":1797008400700,"seq":0,"subscription":"funding-rates.BTC-USD"}"#
          .to_owned(),
      )),
      Some(WsFrame::Close),
    ]);

    let mut client = SyncWsV2Client::connect(&connector, &options).unwrap();
    assert_eq!(
      connector.seen_url.lock().unwrap().as_deref(),
      Some(Network::Mainnet.ws_v2_rpc_url())
    );
    assert_eq!(
      connector.seen_ua.lock().unwrap().as_deref(),
      Some("xtencurl-ws-test/1.0")
    );
    let topic = client
      .subscribe(WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(WsV2BookDepth::Top),
      ))
      .unwrap();
    assert_eq!(topic.as_str(), "orderbooks.1.BTC-USD");

    let ev1 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(ev1, WsV2Event::Subscribed(t) if t.as_str() == "orderbooks.1.BTC-USD"));
    assert!(client.transport().sent.contains(&WsFrame::Pong(vec![9, 8])));

    let ev2 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(
      ev2,
      WsV2Event::Push(p) if matches!(&*p, WsV2PushMessage::FundingRates(_))
    ));

    let closed = client.next_event(None).unwrap_err();
    assert!(closed.is_closed());
    client.close().unwrap();
    assert!(client.transport().closed);

    // Async WS v2 mirror.
    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(
        r#"{"id":"1","result":{"method":"subscribe","status":"OK","subscription":"orderbooks.1.BTC-USD"},"jsonrpc":"2.0"}"#
          .to_owned(),
      )),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsV2Client::connect(&async_conn, &options)).unwrap();
    let _ = block_on(
      async_client.subscribe(WsV2SubscribeParams::Orderbooks(
        WsV2OrderbooksSelector::new()
          .with_market(MarketName::from("BTC-USD"))
          .with_depth(WsV2BookDepth::Top),
      )),
    )
    .unwrap();
    let ev = block_on(async_client.next_event()).unwrap();
    assert!(matches!(ev, WsV2Event::Subscribed(_)));
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
  }

  #[test]
  fn sync_and_async_ws_v1_clients_decode_public_orderbook_stream() {
    let options = WsClientOptions::mainnet();
    let frame = r#"{"type":"DELTA","data":{"t":"DELTA","m":"BTC-USD","b":[{"q":"1.0","p":"92400.0"}],"a":[]},"ts":1000,"seq":1}"#;

    let sync_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(frame.to_owned())),
      Some(WsFrame::Close),
    ]);
    let stream =
      WsV1Stream::Orderbooks(WsV1OrderbooksStream::new().with_market(MarketName::from("BTC-USD")));
    let mut sync_client = SyncWsV1Client::connect(&sync_conn, stream.clone(), &options).unwrap();
    assert_eq!(
      sync_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://api.starknet.extended.exchange/stream.extended.exchange/v1/orderbooks/BTC-USD")
    );
    let events = sync_client
      .next_events::<WsOrderBookData>(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], WsV1Event::Message(_)));
    assert!(
      sync_client
        .next_events::<WsOrderBookData>(None)
        .unwrap_err()
        .is_closed()
    );

    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(frame.to_owned())),
      Some(WsFrame::Close),
    ]);
    let mut async_client =
      block_on(AsyncWsV1Client::connect(&async_conn, stream, &options)).unwrap();
    let events = block_on(async_client.next_events::<WsOrderBookData>()).unwrap();
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], WsV1Event::Message(_)));
    assert!(
      block_on(async_client.next_events::<WsOrderBookData>())
        .unwrap_err()
        .is_closed()
    );
  }

  #[cfg(feature = "ureq")]
  #[test]
  fn ureq_http_client_constructs_from_options() {
    let client = crate::UreqHttpClient::mainnet();
    assert_eq!(client.endpoints().network(), Network::Mainnet);
    let custom = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(Network::Testnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().network(), Network::Testnet);
  }

  #[cfg(feature = "reqwest")]
  #[test]
  fn reqwest_http_client_constructs_from_options() {
    let client = crate::ReqwestHttpClient::testnet();
    assert_eq!(client.endpoints().network(), Network::Testnet);
    let custom = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Network::Mainnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().network(), Network::Mainnet);
  }
}
