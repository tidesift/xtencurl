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

`xtencurl-types` holds the pure Layer 0 wire data models for Extended (XTEN): strongly-typed
identifiers, closed and open enumerations, lossless base-10 decimals, REST envelopes and endpoints
(perpetuals, spot, RFQ, Builder Program, vault, accounts, orders, transfers), and WebSocket v1/v2
frames.

The crate uses `#![forbid(unsafe_code)]`, supports `no_std` with independent `alloc` and `std`
tiers, and contains no sockets, HTTP client, async runtime, or signing dependencies.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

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
