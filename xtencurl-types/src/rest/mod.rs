//! REST `/api/v1` request and response wire models.

/// Extended Builder Program configuration, dashboard statistics, and builder trade models.
pub mod builder;

/// Public market metadata, statistics, order book, trades, candles, funding, OI, assets, vault,
/// and interest rate curve models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod info;

/// Private account metadata, collateral/spot balances, positions, funding payments, fees,
/// leverage, rebates, and asset operation history models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod account;

/// Order placement (CLOB, RFQ, conditional, TP/SL), Stark settlement payloads, order read models,
/// mass cancel requests, and account fills.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod order;

/// Sub-account transfers, Stark withdrawals, bridge configuration/quotes, and deposit/withdrawal
/// status update models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod transfer;
