<div align="center">

<h1>xtencurl</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**A Sans-I/O Extended (XTEN) API client family for Rust.**

Pure `no_std` wire data models, transport-blind REST & WebSocket (v1 + v2 RPC) protocol and signing cores, pluggable HTTP & WebSocket drivers, and an optional CLI.

</div>

---

## Introduction

`xtencurl` splits Extended's (XTEN) wire models and protocol logic from I/O using a flat three-crate
Sans-I/O workspace architecture covering perpetuals, spot, RFQ execution, the Extended Builder
Program, and Arc-settled Starknet-compatible signing:

| Crate | Role |
|-------|------|
| [`xtencurl`] | Umbrella facade re-exporting `xtencurl-types`, `xtencurl-proto`, and optional `tidecurl-transport` sync/async HTTP (`ureq` / `reqwest`) and WebSocket v1 & v2 RPC (`tungstenite` / `tokio-tungstenite`) clients |
| [`xtencurl-proto`] | Transport-blind Sans-I/O protocol core (endpoint resolution, typed REST codecs, cursor pagination, rate-limit tracking, WS v1/v2 state machines, and Starknet SNIP-12 / EIP-712 signing) |
| [`xtencurl-types`] | Pure `no_std` wire data models and `serde` / `strict-serde` codecs for Extended's REST `/api/v1` and WebSocket v1/v2 APIs |

## Status

**Pre-release (`0.0.2`).** Under active development; the public API may change before `1.0`.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## License

`xtencurl` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[`xtencurl`]: https://crates.io/crates/xtencurl
[`xtencurl-proto`]: https://crates.io/crates/xtencurl-proto
[`xtencurl-types`]: https://crates.io/crates/xtencurl-types
[github-badge]: https://img.shields.io/badge/github-tidesift%2Fxtencurl-14532D?style=flat-square&logo=github&logoColor=4ADE80&labelColor=0B1710
[crates-badge]: https://img.shields.io/crates/v/xtencurl?style=flat-square&logo=rust&logoColor=4ADE80&label=crates.io&labelColor=0B1710&color=16A34A
[docs-badge]: https://img.shields.io/docsrs/xtencurl?style=flat-square&logo=docsdotrs&logoColor=4ADE80&label=docs.rs&labelColor=0B1710&color=15803D
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/xtencurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=4ADE80&label=ci&labelColor=0B1710
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/xtencurl?style=flat-square&logo=codecov&logoColor=34D399&label=coverage&labelColor=0B1710
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-1D3A29?style=flat-square&labelColor=0B1710

[github-url]: https://github.com/tidesift/xtencurl
[crates-url]: https://crates.io/crates/xtencurl
[docs-url]: https://docs.rs/xtencurl
[ci-url]: https://github.com/tidesift/xtencurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/xtencurl
