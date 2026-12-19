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

### Changed

- Adopt `tidecurl-utils` (`0.0.1`) across `xtencurl-proto` for strict RFC 3986 `ValidatedEndpoint` / `EndpointUrlError` URL validation, `HttpMethod`, `EncodedBody`, `HttpStatusError`, `JsonError`, `JsonCodec` / `SerdeJson`, RFC 3986 query/path encoding, HTTP status/whitespace helpers, and `utf8_from_string`, dropping the direct `serde_json` dependency from `xtencurl-proto`.

## 0.0.2 (2026-12-16)

### Added

- Initialize the three-crate `xtencurl` workspace (`xtencurl-types`, `xtencurl-proto`, `xtencurl`) and CI workflows.
- Implement Layer 0 `xtencurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, `packvec` `ThinVec<T>` and `Utf8Bytes`, `vitrina::View`, lossless `Decimal`, `serde`, and `strict-serde`) covering Extended REST `/api/v1` envelopes, error codes, IDs, unit-explicit timestamps, Builder Program models, perpetual/spot/RFQ market data, account/position/order/transfer/withdrawal schemas, and WebSocket v1/v2 frames with offline unit and round-trip tests.

### Changed

- Migrate `xtencurl-types` directly onto native `packvec` (`0.1.1`, `vitrina` feature) `Utf8Bytes` and `ThinVec<T>`, removing the transparent slice wrapper and legacy string crate dependency.
