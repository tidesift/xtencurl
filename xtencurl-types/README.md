<div align="center">

<h1>xtencurl-types</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**Pure `no_std` wire data models and `serde` codecs for Extended (XTEN).**

Typed models for Extended's REST `/api/v1` and WebSocket (v1 + v2 RPC) APIs with zero HTTP transport, I/O runtime, or cryptographic dependencies.

</div>

---

## What it is

`xtencurl-types` holds the pure Layer 0 wire data models of `xtencurl`: every strongly-typed
identifier, timestamp, closed/open enumeration, error code, REST `/api/v1` request/response model
(perpetuals, spot, RFQ, Builder Program, vault, interest rate curves, account, orders, transfers,
and withdrawals), and WebSocket v1/v2 frame.

The crate enforces `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]`, supports `no_std` with
independent `alloc` and `std` tiers, uses `packvec` (`ThinVec<T>`, `Utf8Bytes`) for compact
reference-counted response slices and inline-capable UTF-8 strings, derives `const`-capable views
via `vitrina::View`, and owns zero sockets, HTTP clients, async runtimes, or cryptographic signing
dependencies.

### Module layout

- `decimal`: `Decimal` (transparent lossless base-10 decimal serialized strictly as JSON strings,
  ready for future decimal backend swaps).
- `ids`: `OrderId`, `AccountId`, `ClientId`, `BuilderId`, `AssetId`, `VaultId`, `TradeId`,
  `Cursor`, `Nonce`, `TimestampMs`, `TimestampSec` (`SpotBalance.updatedAt` and settlement
  expirations use Unix seconds while other timestamps use Unix milliseconds), and (with `std` or
  `alloc`) `MarketName`, `AssetName`, `ExternalOrderId`, `StarkFeltHex`, and `EvmAddress`.
- `enums`: closed enums (`ApiStatus`, `Side`, `PositionSide`, `TimeInForce`,
  `SelfTradeProtectionLevel`, `OrderTpslType`, `TriggerDirection`, `OrderPriceType`, `OrderSortBy`,
  `CandleType`, `OpenInterestInterval`, `CandleInterval`, `WsV2BookDepth`, `WsV2PriceType`,
  `WsV2CandleType`, `WsV2Method`) and `#[non_exhaustive]` open enums with `Other(Utf8Bytes)`
  (`MarketType`, `MarketStatus`, `TradingHours`, `ReferenceMarket`, `OrderType`, `OrderStatus`,
  `OrderStatusReason`, `TriggerPriceType`, `TradeType`, `DepositStatus`, `WithdrawalStatus`,
  `AssetOperationType`, `AssetOperationStatus`, `AccountStatus`, `WsOrderBookEventType`,
  `WsV1EventType`, `WsV2EventType`).
- `error`: `ErrorCode`, `Pagination`, `Empty`, `ApiError`, `ApiResponse<T>` (`ResponseEnvelope<T>`),
  `EnvelopeError`, and parse/validation errors.
- `rest::info`: `Market`, `MarketStats`, `MarketStatsRow`, `DeleverageLevels`, `DeleverageLevel`,
  `TradingConfig`, `RiskFactorTier`, `L2Config`, `Asset`, `OrderBookSnapshot`, `OrderBookLevel`,
  `PublicTrade`, `Candle` (omitting `v` on mark/index candles), `FundingRatePoint`,
  `OpenInterestPoint`, `SystemStatus`, `ExchangeSettings`, `StarknetConfig`, `VaultSummary`,
  `VaultAprBreakdown`, `VaultPerformancePoint`, `InterestRateSnapshot`, `InterestRateCurvePoint`.
- `rest::builder`: first-class Extended Builder Program models (`BuilderConfig`, `BuilderDashboard`,
  `BuilderTotalStats`, `BuilderDailyStats`, `BuilderTrade`).
- `rest::account`: `AccountInfo`, `UpdateAccountInfoRequest`, `Balance`, `SpotBalance`, `Position`,
  `HistoricalPosition`, `RealisedPnlBreakdown`, `FundingPayment`, `TradingFee`, `LeverageSetting`,
  `AssetOperation`, `RebatesStats`.
- `rest::order`: `NewOrderRequest`, `StarkSettlement`, `StarkSignature`, `LimitOrderSettlement`,
  `DebuggingOrderAmounts`, `ConditionalTrigger`, `TpslTrigger`, `CreateOrderRfq`, `PlacedOrder`,
  `Order`, `OpenOrderTpslTrigger`, `MassCancelRequest`, `AccountTrade`.
- `rest::transfer`: `TransferRequest`, `TransferResponse`, `StarkTransferSettlement`,
  `WithdrawalRequest`, `WithdrawalResponse`, `StarkWithdrawalSettlement`,
  `StarkWithdrawalExpiration`, `BridgeConfig`, `BridgeChainConfig`, `BridgeQuote`,
  `DepositStatusUpdate`, `WithdrawalStatusUpdate`.
- `ws::v1`: `WsV1Stream`, `WsV1OrderbooksStream`, `WsV1CandlesStream`, `WsV1Envelope<T>`,
  `WsOrderBookData`, `WsOrderBookLevel`, `WsPriceData`, `WsAccountEvent`, `WsV1AccountMessage`.
- `ws::v2`: `WsV2RpcId` (accepts both numeric and stringified server IDs), `WsV2Request`,
  `WsV2RequestParams`, `WsV2SubscribeParams`, `WsV2UnsubscribeParams`, `WsV2Response`,
  `WsV2RpcResult`, `WsV2RpcError`, `WsV2PushEnvelope<T>`, `WsV2AccountPayload`,
  `WsV2AccountMessage`.

## Feature flags

`std` is enabled by default. `std` and `alloc` are independent tiers; neither implies the other,
and `serde` / `strict-serde` imply neither.

| Feature | Default | Enables |
|---------|:-------:|---------|
| `std` | yes | Standard library support and full heap-backed REST and WebSocket wire models |
| `alloc` | | Full heap-backed REST and WebSocket wire models without `std` |
| `serde` | | `serde` `Serialize` / `Deserialize` codecs across all enabled wire models |
| `strict-serde` | | `serde` + rejects unknown struct fields and unknown open-enum variants |

## Quick start

Exact decimal parsing and Builder Program fee validation work in core-only `no_std` with zero
features enabled:

```rust
use core::str::FromStr;
use xtencurl_types::{BuilderId, Decimal, rest::builder::BuilderConfig};

let fee = Decimal::from_str("0.0005")?;
let builder = BuilderConfig::try_new(BuilderId::new(42), fee)?;
assert_eq!(
  builder.effective_fee_rate(Decimal::from_str("0.00025")?),
  Some(Decimal::from_str("0.00075")?),
);
# Ok::<(), Box<dyn core::error::Error>>(())
```

Deserializing a live Extended WS v2 RPC acknowledgement carrying stringified `"id": "1"` (`serde`
with `std` or `alloc`):

```rust
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
  use xtencurl_types::ws::v2::{WsV2Response, WsV2RpcId};

  let raw = r#"{"id":"1","result":{"method":"subscribe","status":"OK","subscription":"orderbooks.1.BTC-USD"},"jsonrpc":"2.0"}"#;
  let ack: WsV2Response = serde_json::from_str(raw)?;
  assert!(ack.is_ok());
  assert_eq!(ack.id(), WsV2RpcId::new(1));
  Ok(())
}

#[cfg(not(all(feature = "serde", any(feature = "std", feature = "alloc"))))]
fn main() {}
```

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## Disclaimer

This project is an independent, unofficial open-source SDK developed by the TideSift Authors. It is not affiliated with, endorsed by, sponsored by, or officially connected to Extended or any of its affiliates. All product names, trademarks, and registered trademarks are the property of their respective owners.

This software is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to warranties of merchantability, fitness for a particular purpose, accuracy, reliability, or uninterrupted operation.

Digital asset, perpetual futures, and derivatives trading involve substantial risk of loss and are not suitable for every user. You are solely responsible for your API credentials, private keys, trading strategies, order execution, risk management, and compliance with Extended's terms of service and applicable laws and regulations in your jurisdiction. Test thoroughly on testnet (where available) or with small amounts before using real funds.

Nothing in this repository constitutes financial, investment, legal, or tax advice. To the maximum extent permitted by applicable law, the authors and contributors shall not be liable for any direct, indirect, incidental, special, consequential, or punitive damages, including trading losses, missed executions, liquidations, or loss of funds or data, arising out of or in connection with the use of or inability to use this software, even if advised of the possibility of such damages.

## License

`xtencurl-types` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](../LICENSE-APACHE), [LICENSE-MIT](../LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[github-badge]: https://img.shields.io/badge/github-tidesift%2Fxtencurl-14532D?style=flat-square&logo=github&logoColor=4ADE80&labelColor=0B1710
[crates-badge]: https://img.shields.io/crates/v/xtencurl-types?style=flat-square&logo=rust&logoColor=4ADE80&label=crates.io&labelColor=0B1710&color=16A34A
[docs-badge]: https://img.shields.io/docsrs/xtencurl-types?style=flat-square&logo=docsdotrs&logoColor=4ADE80&label=docs.rs&labelColor=0B1710&color=15803D
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/xtencurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=4ADE80&label=ci&labelColor=0B1710
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/xtencurl?style=flat-square&logo=codecov&logoColor=34D399&label=coverage&labelColor=0B1710
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-1D3A29?style=flat-square&labelColor=0B1710

[github-url]: https://github.com/tidesift/xtencurl
[crates-url]: https://crates.io/crates/xtencurl-types
[docs-url]: https://docs.rs/xtencurl-types
[ci-url]: https://github.com/tidesift/xtencurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/xtencurl
