#!/usr/bin/env python3
"""Mint a signed far-from-market Post-Only Testnet limit order JSON for Tier 2 live wire CI.

This helper uses the official `x10-python-trading-starknet` SDK ONLY for offline SNIP-12 Stark
order signing. It never submits the order itself; `xtencurl`'s Rust `live_wire` test deserializes
the signed `NewOrderRequest` JSON under `strict-serde`, places it via `UreqHttpClient`, verifies
`GetOrdersByExternalId` / `GetOpenOrders`, and immediately cancels it via
`CancelOrderByExternalId`.

Required environment variables:
  - XTENCURL_TESTNET_API_KEY
  - XTENCURL_TESTNET_STARK_PRIVATE_KEY

Optional environment variables (auto-discovered from `/api/v1/user/account/info` when omitted):
  - XTENCURL_TESTNET_VAULT_ID
  - XTENCURL_TESTNET_STARK_PUBLIC_KEY
  - XTENCURL_TESTNET_MARKET (default: BTC-USD)
"""

from __future__ import annotations

import json
import os
import sys
import time
import urllib.request
from datetime import timedelta
from decimal import Decimal, ROUND_FLOOR

TESTNET_API_BASE = "https://api.starknet.sepolia.extended.exchange"
USER_AGENT = "xtencurl-ci/0.0.2"


def api_get(path: str, api_key: str | None = None) -> dict:
    headers = {"User-Agent": USER_AGENT}
    if api_key:
        headers["X-Api-Key"] = api_key
    req = urllib.request.Request(f"{TESTNET_API_BASE}{path}", headers=headers)
    with urllib.request.urlopen(req, timeout=20) as resp:
        payload = json.loads(resp.read().decode("utf-8"))
    if payload.get("status") != "OK" or "data" not in payload:
        raise RuntimeError(f"Extended API GET {path} returned unexpected payload status={payload.get('status')}")
    return payload["data"]


def compute_safe_post_only_buy_price(
    *,
    bid_price: Decimal,
    ask_price: Decimal,
    mark_price: Decimal,
    last_price: Decimal,
    limit_price_floor: Decimal,
    min_price_change: Decimal,
) -> Decimal:
    """Compute a resting Post-Only BUY limit price safely below the market and above the floor."""
    candidates = [p for p in (bid_price, ask_price, mark_price, last_price) if p > 0]
    if not candidates:
        raise RuntimeError("Market has no positive reference price")
    # Anchor at the lowest positive reference price (typically best bid or mark) so Post-Only
    # cannot cross the ask even if the book moves slightly before submission.
    ref_price = min(candidates)

    # Stay comfortably inside Extended's allowed limitPriceFloor band (use 35% of the band, capped
    # at 3% below reference and at least 2 ticks below ref_price).
    floor_fraction = limit_price_floor if Decimal("0") < limit_price_floor < Decimal("1") else Decimal("0.05")
    discount = min(floor_fraction * Decimal("0.35"), Decimal("0.03"))
    raw_price = ref_price * (Decimal("1") - discount)
    ticks = (raw_price / min_price_change).to_integral_value(rounding=ROUND_FLOOR)
    rounded = ticks * min_price_change
    if rounded >= ref_price:
        rounded = ((ref_price / min_price_change).to_integral_value(rounding=ROUND_FLOOR) - Decimal("2")) * min_price_change
    if rounded <= 0:
        raise RuntimeError(f"Computed non-positive order price {rounded}")
    return rounded


def write_github_env(key: str, value: str) -> None:
    env_path = os.environ.get("GITHUB_ENV")
    if not env_path:
        raise RuntimeError("GITHUB_ENV is not set")
    if "\n" in value or "\r" in value:
        raise RuntimeError(f"Refusing to write multi-line value for {key}")
    print(f"::add-mask::{value}", flush=True)
    with open(env_path, "a", encoding="utf-8") as fh:
        fh.write(f"{key}={value}\n")


def main() -> None:
    from x10.config import StarknetDomain
    from x10.core.stark_account import StarkPerpetualAccount
    from x10.models.market import MarketModel
    from x10.models.order import OrderSide, TimeInForce
    from x10.signing.order_object import create_order_object
    from x10.utils.date import utc_now
    from x10.utils.nonce import generate_nonce

    api_key = os.environ["XTENCURL_TESTNET_API_KEY"].strip()
    private_key = os.environ["XTENCURL_TESTNET_STARK_PRIVATE_KEY"].strip()
    if not private_key.startswith(("0x", "0X")):
        private_key = f"0x{private_key}"

    vault_id_env = os.environ.get("XTENCURL_TESTNET_VAULT_ID", "").strip()
    public_key_env = os.environ.get("XTENCURL_TESTNET_STARK_PUBLIC_KEY", "").strip()
    market_name = os.environ.get("XTENCURL_TESTNET_MARKET", "BTC-USD").strip() or "BTC-USD"

    if not vault_id_env or not public_key_env:
        acct_info = api_get("/api/v1/user/account/info", api_key=api_key)
        if not vault_id_env:
            vault_id_env = str(acct_info["l2Vault"])
        if not public_key_env:
            public_key_env = str(acct_info["l2Key"])

    if not public_key_env.startswith(("0x", "0X")):
        public_key_env = f"0x{public_key_env}"

    starknet_cfg = api_get("/api/v1/info/starknet")
    starknet_domain = StarknetDomain(
        name=str(starknet_cfg["name"]),
        version=str(starknet_cfg["version"]),
        chain_id=str(starknet_cfg["chainId"]),
        revision=str(starknet_cfg["revision"]),
    )

    markets = api_get(f"/api/v1/info/markets?market={market_name}")
    if not markets:
        raise RuntimeError(f"Market {market_name} not found on Extended Testnet")
    market = MarketModel.model_validate(markets[0])

    safe_price = compute_safe_post_only_buy_price(
        bid_price=market.market_stats.bid_price,
        ask_price=market.market_stats.ask_price,
        mark_price=market.market_stats.mark_price,
        last_price=market.market_stats.last_price,
        limit_price_floor=market.trading_config.limit_price_floor,
        min_price_change=market.trading_config.min_price_change,
    )
    qty = market.trading_config.min_order_size
    nonce = generate_nonce()
    ext_id = f"xtencurl-ci-{int(time.time())}-{nonce}"

    account = StarkPerpetualAccount(
        vault=int(vault_id_env),
        private_key=private_key,
        public_key=public_key_env,
        api_key=api_key,
    )
    order = create_order_object(
        account=account,
        market=market,
        amount_of_synthetic=qty,
        price=safe_price,
        side=OrderSide.BUY,
        starknet_domain=starknet_domain,
        post_only=True,
        time_in_force=TimeInForce.GTT,
        expire_time=utc_now() + timedelta(minutes=10),
        order_external_id=ext_id,
        nonce=nonce,
    )
    payload_dict = order.to_api_request_json(exclude_none=True)
    payload_json = json.dumps(payload_dict, separators=(",", ":"))
    write_github_env("XTENCURL_TESTNET_SIGNED_ORDER_JSON", payload_json)
    print(
        f"Minted signed Testnet Post-Only BUY order for {market.name}: qty={qty} price={safe_price} externalId={ext_id}",
        flush=True,
    )


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"ERROR: failed to mint signed Testnet order: {type(exc).__name__}: {exc}", file=sys.stderr)
        sys.exit(1)
