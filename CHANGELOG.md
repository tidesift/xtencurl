# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Added

- Implement Layer 1A transport-blind Sans-I/O protocol core in `xtencurl-proto` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, zero cryptographic dependencies):
  - Network environments (`Mainnet` / `Testnet`), SNIP-12 / EIP-712 domain constants, validated `EndpointOptions` / `Endpoints`, mandatory `User-Agent` enforcement, and redacted `ApiKey` / `ApiKeySource` + two-phase `SettlementSigner` boundary traits.
  - Deterministic rolling-window `RateLimitBudget` and dual-bucket `ExtendedRateLimiter` (`Standard`/`Tier1`/`Tier2`/`Tier3` general REST + dedicated `60 req/min` RFQ order bucket) plus monotonic `NonceGenerator` (`1..=MAX_SAFE_NONCE`) and order/withdrawal/transfer expiration buffer helpers.
  - 47 typed REST `/api/v1` `HttpOperation`s across public info/vault/interest, Builder Program, private account/balances/positions/orders/trades/funding/fees/leverage, CLOB/RFQ order placement & cancellation, and transfers/withdrawals/bridge, with pluggable `JsonCodec` and envelope decoders handling HTTP 401 empty bodies and HTTP 403 HTML edge rejections.
  - Transport-blind WebSocket v1 URL-routed (`seq` starting at `1`) and WebSocket v2 multiplexed JSON-RPC 2.0 (`seq` starting at `0`, stringified RPC `"id"` correlation, topic replay, keepalive/silence deadlines) session state machines plus deterministic `L2BookState` (`SNAPSHOT` and cumulative/additive `DELTA` applier).
- Implement Layer 2 HTTP and WebSocket clients in `xtencurl` built on `tidecurl-transport` (`0.0.1`), gated behind optional features (`transport`, `ureq`, `reqwest`, `tungstenite`, `tokio-tungstenite`):
  - `xtencurl::http`: `SyncHttpClient<T>`, `AsyncHttpClient<T>`, `UreqHttpClient`, `ReqwestHttpClient`, `build_raw_request`, and `HttpClientError<E>` with automatic `User-Agent` attachment and redacted `X-Api-Key` headers.
  - `xtencurl::ws`: `SyncWsV2Client<T>`, `AsyncWsV2Client<T>`, `SyncWsV1Client<T>`, `AsyncWsV1Client<T>`, concrete `Tungstenite*` / `TokioTungstenite*` aliases, `WsClientOptions`, `build_connect_options`, and `WsClientError<E>` with automatic RFC 6455 Ping/Pong handling and monotonic keepalive/silence timers.
- Add live wire integration suite (`xtencurl/tests/live_wire.rs`), `.github/workflows/live-public.yml` (Tier 0 zero-secret Testnet & Mainnet public REST/WS verification under `strict-serde` across sync `ureq`/`tungstenite` and async `reqwest`/`tokio-tungstenite`), offline coverage guard (`xtencurl/tests/live_coverage_guard.rs`), sanitized live wire fixtures (`xtencurl/tests/live_fixtures.rs`), and `.github/workflows/testnet-live.yml` (weekly and manual `workflow_dispatch` authenticated Testnet suite with identical pre/post cleanup, redacted `<= 1.0 USDC` post-run balance verification, `< 100 USDC` pay gate, guarded `ci/mint_testnet_order.py` with offline CI self-tests, strictly read-only Tier 1 across all 19 private reads + WS v1 `/account`, Tier 2 do-and-undo + refused-on-purpose coverage of all 10 mutating/refused operations, and balance-gated Tier 2 IOC round-trip).

### Changed

- **Breaking:** Preserve HTTP status, version, and headers across `xtencurl::http`: `SyncHttpClient::execute`, `SyncHttpClient::execute_with_codec`, `AsyncHttpClient::execute`, and `AsyncHttpClient::execute_with_codec` now return `http::Response<Op::Response>` (`.into_body()` extracts the decoded payload), `HttpClientError::Decode` now holds `FailedResponse<DecodeError>` instead of a bare `DecodeError`, and `FailedResponse` is re-exported from `xtencurl::http` and `xtencurl`. Decoding now routes exclusively through `RawHttpResponse::decode_with`; `send_encoded()` is unchanged.
- Adopt `tidecurl-utils` (`0.0.1`) across `xtencurl-proto` for strict RFC 3986 `ValidatedEndpoint` / `EndpointUrlError` URL validation, `HttpMethod`, `EncodedBody`, `HttpStatusError`, `JsonError`, `JsonCodec` / `SerdeJson`, RFC 3986 query/path encoding, HTTP status/whitespace helpers, and `utf8_from_string`, dropping the direct `serde_json` dependency from `xtencurl-proto`.

### Fixed

- Align `xtencurl-types` and `xtencurl-proto` with live Extended Mainnet and Testnet wire schemas under `strict-serde`:
  - `SystemStatus` (`operationalStatus`), `ExchangeSettings` (`starknetContractAddress`), `Market` (`subCategory`, `description`), `TradingConfig` (`hourlyFundingRateCap`, `openInterestLimit`, `postWithdrawalMarginFactor`, `uPnlWithdrawable`), `MarketStatsRow` (`stats`), `Asset` (`isActive`, `starkexId`, `starkexResolution`, `symbol`, `description`, `uiName`, `version`, `type`, `canBeUsedAsCollateral`, `isVaultShare`, `riskFactors`, `availableForTradeFactors`), `VaultAprBreakdown` (`baseApr`, `maxExtraApr`), `VaultPerformance`, and `InterestRateCurvesResponse` / `LatestInterestRateCurveResponse`.
  - `AccountInfo` (`id` alias), `SpotBalance` (`accountId`), `Position` (`tpPrice`, `slPrice`), `Order` (optional `price`, `rfqStartPrice`, `cancelledQty`, `chaseOrder`), `AssetOperation` (string or numeric `asset`), and compact WS `DepositStatusUpdate` / `WithdrawalStatusUpdate` payloads.
  - WebSocket v2 `/v2/rpc` `unsubscribe` now sends the `{scope, selector}` parameter object expected by Extended's server, `WsV2Response` accepts omitted/`null` `id` on JSON-RPC parse errors (`-32700`), and `WsV2AccountMessage` accepts `isSnapshot` and wrapped `deposit`/`withdrawal` inside `data`.
- Align private account, balance, position, order, trade, funding, rebate, asset-operation, and WS v1 `/account` models with live Extended Testnet and API docs schemas under `strict-serde` (`AccountInfo::account_index_for_key_generation`, `Balance::account_health`, `Position::paid_funding_fee`, `FundingPayment::value`, `AssetOperation` integer `id` / `statusReason` / `amount2` / `asset2`, `RebatesStats` tier/RWA/spot fields, `Order` `twap` / `prevOrderId` / `tpslType` alias, `AccountTrade` `externalId` alias, `DepositStatusUpdate::is_migration`, wrapped WS v1 `DEPOSIT`/`WITHDRAWAL` payloads, and newly documented open enum variants), and aggregate all Tier 1 private live-wire check diagnostics in `xtencurl/tests/live_wire.rs`.
- Mark `GetBuilderDashboard` (`GET /api/v1/info/builder/dashboard`) as an unauthenticated public endpoint (`REQUIRES_AUTH = false`), add the live rolling-window summary lists (`day`, `week`, `month`) to `BuilderDashboard`, and align `WsV2EventType::PricesMark` / `PricesIndex` with Extended's live WebSocket v2 `"PRICES.MP"` / `"PRICES.IP"` event tags (while retaining legacy `"PRICES.MARK"` / `"PRICES.INDEX"` deserialization aliases).

## 0.0.2 (2026-12-16)

### Added

- Initialize the three-crate `xtencurl` workspace (`xtencurl-types`, `xtencurl-proto`, `xtencurl`) and CI workflows.
- Implement Layer 0 `xtencurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, `packvec` `ThinVec<T>` and `Utf8Bytes`, `vitrina::View`, lossless `Decimal`, `serde`, and `strict-serde`) covering Extended REST `/api/v1` envelopes, error codes, IDs, unit-explicit timestamps, Builder Program models, perpetual/spot/RFQ market data, account/position/order/transfer/withdrawal schemas, and WebSocket v1/v2 frames with offline unit and round-trip tests.

### Changed

- Migrate `xtencurl-types` directly onto native `packvec` (`0.1.1`, `vitrina` feature) `Utf8Bytes` and `ThinVec<T>`, removing the transparent slice wrapper and legacy string crate dependency.
