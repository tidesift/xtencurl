# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

## 0.0.2 (2026-12-16)

### Added

- Initialize the three-crate `xtencurl` workspace (`xtencurl-types`, `xtencurl-proto`, `xtencurl`) and CI workflows.
- Implement Layer 0 `xtencurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, `packvec` `ThinVec<T>` and `Utf8Bytes`, `vitrina::View`, lossless `Decimal`, `serde`, and `strict-serde`) covering Extended REST `/api/v1` envelopes, error codes, IDs, unit-explicit timestamps, Builder Program models, perpetual/spot/RFQ market data, account/position/order/transfer/withdrawal schemas, and WebSocket v1/v2 frames with offline unit and round-trip tests.

### Changed

- Migrate `xtencurl-types` directly onto native `packvec` (`0.1.1`, `vitrina` feature) `Utf8Bytes` and `ThinVec<T>`, removing the transparent slice wrapper and legacy string crate dependency.
