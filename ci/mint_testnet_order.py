#!/usr/bin/env python3
"""Guarded Extended Testnet signer and account lifecycle helper for live wire CI.

Subcommands:
  - `--self-test`: Offline unit tests verifying all signing and balance/state safety guards
    (zero network I/O, zero external SDK imports).
  - `cleanup --state-file <path>`: Identical pre-run and `if: always()` post-run cleanup:
    cancels all open orders, disables the dead-man's switch, closes any open perpetual position
    via a signed reduce-only IOC order, and (when `--state-file` exists) restores saved account
    description and per-market leverage settings.
  - `snapshot-before --state-file <path>`: Snapshots starting collateral balance/equity, account
    description, and per-market leverage settings into `--state-file`, emits `allow_pay=true|false`
    to `$GITHUB_OUTPUT` (false with a warning below 100 USDC), and prints ONLY the redacted
    starting balance.
  - `verify-after --state-file <path>`: Prints ONLY redacted before/after/spent USDC balances
    (never account ID, vault ID, API key, or Stark keys) and fails non-zero if more than
    1.0 USDC is gone, any position or open order remains, or account description / leverage
    drifted.
  - `sign --op <op> --params-json <json> [--ephemeral]`: Produces a guarded signed JSON payload
    on stdout for `resting_order`, `ioc_order`, `rfq_order`, `transfer`, or `withdrawal`.
    Risky refusal operations (`rfq_order`, `transfer`, `withdrawal`) hard-require `--ephemeral`
    and never load or touch the CI Stark private key.
"""

from __future__ import annotations

import argparse
import json
import os
import secrets
import sys
import time
import unittest
import urllib.error
import urllib.request
from datetime import timedelta
from decimal import Decimal, ROUND_CEILING, ROUND_FLOOR
from pathlib import Path
from typing import Any

TESTNET_API_BASE = "https://api.starknet.sepolia.extended.exchange"
USER_AGENT = "xtencurl-ci/0.0.3"

MAX_ALLOWED_SPEND_USDC = Decimal("1.0")
MIN_PAY_BALANCE_USDC = Decimal("100.0")
MAX_IOC_NOTIONAL_USDC = Decimal("25.0")
MAX_ORDER_EXPIRY_SECS = 600
MAX_WITHDRAWAL_REFUSAL_EXPIRY_SECS = 300
REFUSAL_AMOUNT_USDC = Decimal("0.01")
NONEXISTENT_ACCOUNT_ID = 999_999_999
NONEXISTENT_VAULT_ID = 999_999_999
BURN_STARK_RECIPIENT = "0x1"

CI_ALLOWED_OPS = frozenset({"resting_order", "ioc_order"})
EPHEMERAL_ONLY_OPS = frozenset({"rfq_order", "transfer", "withdrawal"})
ALL_SIGN_OPS = CI_ALLOWED_OPS | EPHEMERAL_ONLY_OPS


def redact_sensitive(text: str, secrets_to_mask: list[str]) -> str:
    """Replace any sensitive token or identifier with `[REDACTED]`."""
    out = text
    for item in secrets_to_mask:
        s = str(item).strip()
        if s and len(s) >= 2:
            out = out.replace(s, "[REDACTED]")
    return out


def api_request(
    method: str,
    path: str,
    *,
    api_key: str | None = None,
    body: dict[str, Any] | None = None,
    allow_404: bool = False,
) -> tuple[int, dict[str, Any] | None]:
    headers = {"User-Agent": USER_AGENT}
    if api_key:
        headers["X-Api-Key"] = api_key
    data_bytes = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data_bytes = json.dumps(body, separators=(",", ":")).encode("utf-8")
    req = urllib.request.Request(
        f"{TESTNET_API_BASE}{path}",
        data=data_bytes,
        headers=headers,
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            status = resp.status
            raw = resp.read().decode("utf-8").strip()
            payload = json.loads(raw) if raw else None
            return status, payload
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace").strip()
        if allow_404 and err.code == 404:
            return 404, None
        parsed_err = None
        if raw:
            try:
                parsed_err = json.loads(raw)
            except json.JSONDecodeError:
                parsed_err = None
        err_summary = ""
        if isinstance(parsed_err, dict) and isinstance(parsed_err.get("error"), dict):
            code = parsed_err["error"].get("code")
            msg = parsed_err["error"].get("message")
            err_summary = f" api_code={code} msg={msg!r}"
        raise RuntimeError(
            f"Extended API {method} {path} failed with HTTP {err.code}{err_summary}"
        ) from None


def api_get_data(
    path: str,
    *,
    api_key: str | None = None,
    allow_404: bool = False,
) -> Any:
    status, payload = api_request("GET", path, api_key=api_key, allow_404=allow_404)
    if allow_404 and status == 404:
        return None
    if not isinstance(payload, dict) or payload.get("status") != "OK" or "data" not in payload:
        raise RuntimeError(
            f"Extended API GET {path} returned unexpected payload status={payload.get('status') if isinstance(payload, dict) else None}"
        )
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
    """Compute a resting Post-Only BUY limit price safely below market and above the floor."""
    candidates = [p for p in (bid_price, ask_price, mark_price, last_price) if p > 0]
    if not candidates:
        raise RuntimeError("Market has no positive reference price")
    ref_price = min(candidates)

    floor_fraction = (
        limit_price_floor
        if Decimal("0") < limit_price_floor < Decimal("1")
        else Decimal("0.05")
    )
    discount = min(floor_fraction * Decimal("0.35"), Decimal("0.03"))
    raw_price = ref_price * (Decimal("1") - discount)
    ticks = (raw_price / min_price_change).to_integral_value(rounding=ROUND_FLOOR)
    rounded = ticks * min_price_change
    if rounded >= ref_price:
        rounded = (
            (ref_price / min_price_change).to_integral_value(rounding=ROUND_FLOOR)
            - Decimal("2")
        ) * min_price_change
    if rounded <= 0:
        raise RuntimeError(f"Computed non-positive order price {rounded}")
    return rounded


def round_price_to_tick(price: Decimal, tick: Decimal, *, round_up: bool) -> Decimal:
    rounding = ROUND_CEILING if round_up else ROUND_FLOOR
    ticks = (price / tick).to_integral_value(rounding=rounding)
    rounded = ticks * tick
    if rounded <= 0:
        raise ValueError(f"Rounded price must be positive, got {rounded}")
    return rounded


def validate_sign_request(
    *,
    op: str,
    ephemeral: bool,
    params: dict[str, Any],
    market_info: dict[str, Any] | None = None,
) -> None:
    """Hard safety guard enforcing ephemeral-only ops, sizing, price, and expiry invariants."""
    if op not in ALL_SIGN_OPS:
        raise ValueError(f"Unsupported signing op `{op}` (allowed: {sorted(ALL_SIGN_OPS)})")

    if op in EPHEMERAL_ONLY_OPS and not ephemeral:
        raise ValueError(
            f"Operation `{op}` is restricted to ephemeral keys only; pass --ephemeral"
        )

    if op in CI_ALLOWED_OPS and ephemeral:
        raise ValueError(f"Operation `{op}` is a CI-key operation and must not pass --ephemeral")

    if op == "resting_order":
        if market_info is None:
            raise ValueError("resting_order validation requires market_info")
        if market_info.get("is_rfq"):
            raise ValueError("resting_order must target a non-RFQ market")
        side = str(params.get("side", "BUY")).upper()
        if side != "BUY":
            raise ValueError("resting_order guard allows BUY side only")
        post_only = params.get("post_only", True)
        if post_only is not True:
            raise ValueError("resting_order must be post_only=True")
        tif = str(params.get("time_in_force", "GTT")).upper()
        if tif != "GTT":
            raise ValueError("resting_order must use time_in_force=GTT")
        expire_secs = int(params.get("expire_secs", MAX_ORDER_EXPIRY_SECS))
        if expire_secs <= 0 or expire_secs > MAX_ORDER_EXPIRY_SECS:
            raise ValueError(
                f"resting_order expire_secs={expire_secs} must be in 1..={MAX_ORDER_EXPIRY_SECS}"
            )
        min_order_size = Decimal(str(market_info["min_order_size"]))
        qty = Decimal(str(params.get("qty", min_order_size)))
        if qty != min_order_size:
            raise ValueError(
                f"resting_order qty={qty} must equal market min_order_size={min_order_size}"
            )
        ref_price = Decimal(str(market_info["ref_price"]))
        floor_frac = Decimal(str(market_info["limit_price_floor"]))
        price = Decimal(str(params["price"]))
        if price <= 0:
            raise ValueError("resting_order price must be positive")
        min_discount = min(floor_frac * Decimal("0.20"), Decimal("0.01"))
        max_allowed = ref_price * (Decimal("1") - min_discount)
        min_allowed = ref_price * (Decimal("1") - floor_frac)
        if price > max_allowed:
            raise ValueError(
                f"resting_order price={price} is too close to ref_price={ref_price} (max {max_allowed})"
            )
        if price < min_allowed:
            raise ValueError(
                f"resting_order price={price} falls below market floor {min_allowed}"
            )
        return

    if op == "ioc_order":
        if market_info is None:
            raise ValueError("ioc_order validation requires market_info")
        if market_info.get("is_rfq"):
            raise ValueError("ioc_order must target a non-RFQ market")
        side = str(params.get("side", "")).upper()
        if side not in ("BUY", "SELL"):
            raise ValueError(f"ioc_order invalid side={side!r}")
        if params.get("post_only", False) is not False:
            raise ValueError("ioc_order must have post_only=False")
        tif = str(params.get("time_in_force", "IOC")).upper()
        if tif != "IOC":
            raise ValueError("ioc_order must use time_in_force=IOC")
        expire_secs = int(params.get("expire_secs", 120))
        if expire_secs <= 0 or expire_secs > MAX_ORDER_EXPIRY_SECS:
            raise ValueError(
                f"ioc_order expire_secs={expire_secs} must be in 1..={MAX_ORDER_EXPIRY_SECS}"
            )
        reduce_only = bool(params.get("reduce_only", False))
        min_order_size = Decimal(str(market_info["min_order_size"]))
        qty = Decimal(str(params.get("qty", min_order_size)))
        if qty <= 0:
            raise ValueError("ioc_order qty must be positive")
        if not reduce_only and qty != min_order_size:
            raise ValueError(
                f"non-reduce-only ioc_order qty={qty} must equal min_order_size={min_order_size}"
            )
        price = Decimal(str(params["price"]))
        if price <= 0:
            raise ValueError("ioc_order price must be positive")
        notional = qty * price
        if not reduce_only and notional > MAX_IOC_NOTIONAL_USDC:
            raise ValueError(
                f"ioc_order notional={notional} exceeds hard cap {MAX_IOC_NOTIONAL_USDC} USDC"
            )
        return

    if op == "rfq_order":
        if market_info is None:
            raise ValueError("rfq_order validation requires market_info")
        if market_info.get("is_rfq"):
            raise ValueError("rfq_order refusal must target a non-RFQ market")
        if params.get("post_only", True) is not True:
            raise ValueError("rfq_order refusal must be post_only=True")
        tif = str(params.get("time_in_force", "GTT")).upper()
        if tif != "GTT":
            raise ValueError("rfq_order refusal must use time_in_force=GTT")
        expire_secs = int(params.get("expire_secs", 300))
        if expire_secs <= 0 or expire_secs > MAX_ORDER_EXPIRY_SECS:
            raise ValueError(
                f"rfq_order expire_secs={expire_secs} must be in 1..={MAX_ORDER_EXPIRY_SECS}"
            )
        min_order_size = Decimal(str(market_info["min_order_size"]))
        qty = Decimal(str(params.get("qty", min_order_size)))
        if qty != min_order_size:
            raise ValueError("rfq_order refusal qty must equal min_order_size")
        ref_price = Decimal(str(market_info["ref_price"]))
        price = Decimal(str(params["price"]))
        if price <= 0 or price >= ref_price:
            raise ValueError("rfq_order refusal price must be strictly below ref_price")
        return

    if op == "transfer":
        amount = Decimal(str(params.get("amount", "")))
        if amount != REFUSAL_AMOUNT_USDC:
            raise ValueError(
                f"transfer refusal amount must be {REFUSAL_AMOUNT_USDC}, got {amount}"
            )
        to_account = int(params.get("to_account", 0))
        to_vault = int(params.get("to_vault", 0))
        from_account = int(params.get("from_account", -1))
        from_vault = int(params.get("from_vault", -1))
        if to_account != NONEXISTENT_ACCOUNT_ID or to_vault != NONEXISTENT_VAULT_ID:
            raise ValueError(
                f"transfer refusal must target nonexistent account/vault {NONEXISTENT_ACCOUNT_ID}"
            )
        if to_account == from_account or to_vault == from_vault:
            raise ValueError("transfer refusal target must differ from source account/vault")
        return

    if op == "withdrawal":
        amount = Decimal(str(params.get("amount", "")))
        if amount != REFUSAL_AMOUNT_USDC:
            raise ValueError(
                f"withdrawal refusal amount must be {REFUSAL_AMOUNT_USDC}, got {amount}"
            )
        exp_offset = int(params.get("expiration_offset_secs", 0))
        if exp_offset <= 0 or exp_offset > MAX_WITHDRAWAL_REFUSAL_EXPIRY_SECS:
            raise ValueError(
                f"withdrawal refusal expiration_offset_secs={exp_offset} must be in 1..={MAX_WITHDRAWAL_REFUSAL_EXPIRY_SECS}"
            )
        recipient = str(params.get("recipient", "")).lower()
        if recipient != BURN_STARK_RECIPIENT:
            raise ValueError(
                f"withdrawal refusal recipient must be burn address {BURN_STARK_RECIPIENT}"
            )
        return


def evaluate_post_run_state(
    *,
    balance_before: Decimal,
    balance_after: Decimal,
    open_positions: list[dict[str, Any]],
    open_orders: list[dict[str, Any]],
    original_description: str,
    current_description: str,
    original_leverages: dict[str, str],
    current_leverages: dict[str, str],
) -> tuple[Decimal, list[str]]:
    """Evaluate all post-run money-preservation and cleanliness invariants."""
    spent = balance_before - balance_after
    violations: list[str] = []

    if spent > MAX_ALLOWED_SPEND_USDC:
        violations.append(
            f"balance loss {spent:.6f} USDC exceeds hard limit of {MAX_ALLOWED_SPEND_USDC:.1f} USDC"
        )

    nonzero_positions = [
        p for p in open_positions if Decimal(str(p.get("size", "0"))) != Decimal("0")
    ]
    if nonzero_positions:
        markets = [str(p.get("market", "unknown")) for p in nonzero_positions]
        violations.append(f"{len(nonzero_positions)} open position(s) remain: {markets}")

    if open_orders:
        markets = sorted({str(o.get("market", "unknown")) for o in open_orders})
        violations.append(f"{len(open_orders)} open order(s) remain on markets: {markets}")

    if current_description != original_description:
        violations.append("account description was not restored to pre-run value")

    for market, orig_lev in sorted(original_leverages.items()):
        cur_lev = current_leverages.get(market)
        if cur_lev is not None and Decimal(cur_lev) != Decimal(orig_lev):
            violations.append(
                f"market {market} leverage drifted from {orig_lev} to {cur_lev}"
            )

    return spent, violations


def should_allow_pay(balance_before: Decimal) -> bool:
    return balance_before >= MIN_PAY_BALANCE_USDC


def _write_github_output(key: str, value: str) -> None:
    out_path = os.environ.get("GITHUB_OUTPUT")
    if out_path:
        with open(out_path, "a", encoding="utf-8") as fh:
            fh.write(f"{key}={value}\n")


def _load_ci_credentials(require_stark: bool = False) -> dict[str, str]:
    api_key = os.environ["XTENCURL_TESTNET_API_KEY"].strip()
    if not api_key:
        raise RuntimeError("XTENCURL_TESTNET_API_KEY is empty")
    creds: dict[str, str] = {"api_key": api_key}
    priv = os.environ.get("XTENCURL_TESTNET_STARK_PRIVATE_KEY", "").strip()
    if require_stark and not priv:
        raise RuntimeError("XTENCURL_TESTNET_STARK_PRIVATE_KEY is required for this operation")
    if priv:
        if not priv.startswith(("0x", "0X")):
            priv = f"0x{priv}"
        creds["private_key"] = priv
    vault_id = os.environ.get("XTENCURL_TESTNET_VAULT_ID", "").strip()
    if vault_id:
        creds["vault_id"] = vault_id
    pub = os.environ.get("XTENCURL_TESTNET_STARK_PUBLIC_KEY", "").strip()
    if pub:
        if not pub.startswith(("0x", "0X")):
            pub = f"0x{pub}"
        creds["public_key"] = pub
    return creds


def _discover_account_context(api_key: str) -> dict[str, Any]:
    info = api_get_data("/api/v1/user/account/info", api_key=api_key)
    account_id = int(info.get("accountId", info.get("id")))
    vault_id = int(info["l2Vault"])
    l2_key = str(info["l2Key"])
    if not l2_key.startswith(("0x", "0X")):
        l2_key = f"0x{l2_key}"
    return {
        "account_id": account_id,
        "vault_id": vault_id,
        "l2_key": l2_key,
        "description": str(info.get("description", "")),
    }


def _fetch_balance_equity(api_key: str) -> tuple[Decimal, bool]:
    data = api_get_data("/api/v1/user/balance", api_key=api_key, allow_404=True)
    if data is None:
        return Decimal("0"), True
    return Decimal(str(data["equity"])), False


def _fetch_leverage_map(api_key: str) -> dict[str, str]:
    rows = api_get_data("/api/v1/user/leverage", api_key=api_key)
    result: dict[str, str] = {}
    if isinstance(rows, list):
        for row in rows:
            mkt = str(row["market"])
            result[mkt] = str(row["leverage"])
    return result


def _fetch_starknet_domain():
    from x10.config import StarknetDomain

    cfg = api_get_data("/api/v1/info/starknet")
    return StarknetDomain(
        name=str(cfg["name"]),
        version=str(cfg["version"]),
        chain_id=str(cfg["chainId"]),
        revision=str(cfg["revision"]),
    )


def _fetch_market_raw(market_name: str) -> dict[str, Any]:
    markets = api_get_data(f"/api/v1/info/markets?market={market_name}")
    if not markets:
        raise RuntimeError(f"Market {market_name} not found on Extended Testnet")
    return markets[0]


def _market_ref_price(market_raw: dict[str, Any]) -> Decimal:
    stats = market_raw["marketStats"]
    candidates = [
        Decimal(str(stats[k]))
        for k in ("bidPrice", "askPrice", "markPrice", "lastPrice")
        if Decimal(str(stats.get(k, "0"))) > 0
    ]
    if not candidates:
        raise RuntimeError(f"Market {market_raw['name']} has no positive reference price")
    return min(candidates)


def _make_ephemeral_stark_keypair() -> tuple[str, str]:
    from fast_stark_crypto import generate_keypair_from_eth_signature

    priv_int, pub_int = generate_keypair_from_eth_signature("0x" + secrets.token_hex(65))
    return hex(priv_int), hex(pub_int)


def _sign_order_payload(
    *,
    market_raw: dict[str, Any],
    starknet_domain: Any,
    vault_id: int,
    private_key: str,
    public_key: str,
    api_key: str,
    side_str: str,
    qty: Decimal,
    price: Decimal,
    post_only: bool,
    tif_str: str,
    reduce_only: bool,
    expire_secs: int,
    external_id_prefix: str,
) -> dict[str, Any]:
    from x10.core.stark_account import StarkPerpetualAccount
    from x10.models.market import MarketModel
    from x10.models.order import OrderSide, TimeInForce
    from x10.signing.order_object import create_order_object
    from x10.utils.date import utc_now
    from x10.utils.nonce import generate_nonce

    market_model = MarketModel.model_validate(market_raw)
    account = StarkPerpetualAccount(
        vault=vault_id,
        private_key=private_key,
        public_key=public_key,
        api_key=api_key,
    )
    nonce = generate_nonce()
    ext_id = f"{external_id_prefix}-{int(time.time())}-{nonce}"
    side = OrderSide.BUY if side_str == "BUY" else OrderSide.SELL
    tif = TimeInForce.GTT if tif_str == "GTT" else TimeInForce.IOC
    order = create_order_object(
        account=account,
        market=market_model,
        amount_of_synthetic=qty,
        price=price,
        side=side,
        starknet_domain=starknet_domain,
        post_only=post_only,
        reduce_only=reduce_only,
        time_in_force=tif,
        expire_time=utc_now() + timedelta(seconds=expire_secs),
        order_external_id=ext_id,
        nonce=nonce,
    )
    return order.to_api_request_json(exclude_none=True)


def cmd_cleanup(state_file: Path | None) -> None:
    creds = _load_ci_credentials(require_stark=False)
    api_key = creds["api_key"]

    # 1. Cancel all open orders.
    api_request(
        "POST",
        "/api/v1/user/order/massCancel",
        api_key=api_key,
        body={"cancelAll": True},
    )

    # 2. Disable dead-man's switch.
    api_request(
        "POST",
        "/api/v1/user/deadmanswitch?countdownTime=0",
        api_key=api_key,
    )

    # 3. Close any open perpetual positions via reduce-only IOC orders.
    positions = api_get_data("/api/v1/user/positions", api_key=api_key) or []
    open_positions = [
        p for p in positions if Decimal(str(p.get("size", "0"))) != Decimal("0")
    ]
    closed_count = 0
    if open_positions:
        if "private_key" not in creds:
            print(
                f"::warning::Cleanup found {len(open_positions)} open position(s) but XTENCURL_TESTNET_STARK_PRIVATE_KEY is unset.",
                flush=True,
            )
        else:
            acct = _discover_account_context(api_key)
            vault_id = int(creds.get("vault_id", acct["vault_id"]))
            pub_key = creds.get("public_key", acct["l2_key"])
            domain = _fetch_starknet_domain()
            for pos in open_positions:
                mkt_name = str(pos["market"])
                size = abs(Decimal(str(pos["size"])))
                pos_side = str(pos.get("side", "LONG")).upper()
                close_side = "SELL" if pos_side == "LONG" else "BUY"
                mkt_raw = _fetch_market_raw(mkt_name)
                tc = mkt_raw["tradingConfig"]
                stats = mkt_raw["marketStats"]
                tick = Decimal(str(tc["minPriceChange"]))
                floor_frac = Decimal(str(tc.get("limitPriceFloor", "0.05")))
                cap_frac = Decimal(str(tc.get("limitPriceCap", "0.05")))
                mark = Decimal(str(stats.get("markPrice", "0")))
                bid = Decimal(str(stats.get("bidPrice", "0")))
                ask = Decimal(str(stats.get("askPrice", "0")))
                if close_side == "SELL":
                    base_ref = bid if bid > 0 else mark
                    raw_px = base_ref * (Decimal("1") - min(floor_frac * Decimal("0.5"), Decimal("0.02")))
                    px = round_price_to_tick(raw_px, tick, round_up=False)
                else:
                    base_ref = ask if ask > 0 else mark
                    raw_px = base_ref * (Decimal("1") + min(cap_frac * Decimal("0.5"), Decimal("0.02")))
                    px = round_price_to_tick(raw_px, tick, round_up=True)
                payload = _sign_order_payload(
                    market_raw=mkt_raw,
                    starknet_domain=domain,
                    vault_id=vault_id,
                    private_key=creds["private_key"],
                    public_key=pub_key,
                    api_key=api_key,
                    side_str=close_side,
                    qty=size,
                    price=px,
                    post_only=False,
                    tif_str="IOC",
                    reduce_only=True,
                    expire_secs=120,
                    external_id_prefix="xtencurl-ci-close",
                )
                api_request("POST", "/api/v1/user/order", api_key=api_key, body=payload)
                closed_count += 1
            time.sleep(1.5)

    # 4. Restore saved account description & leverage settings if state-file exists.
    restored_desc = False
    restored_levs = 0
    if state_file and state_file.is_file():
        saved = json.loads(state_file.read_text(encoding="utf-8"))
        orig_desc = saved.get("original_description")
        if orig_desc is not None:
            acct = _discover_account_context(api_key)
            if acct["description"] != orig_desc:
                api_request(
                    "PATCH",
                    "/api/v1/user/account/info",
                    api_key=api_key,
                    body={"description": orig_desc},
                )
                restored_desc = True
        orig_levs = saved.get("original_leverages") or {}
        if orig_levs:
            cur_levs = _fetch_leverage_map(api_key)
            for mkt, orig_lev in orig_levs.items():
                cur_lev = cur_levs.get(mkt)
                if cur_lev is not None and Decimal(cur_lev) != Decimal(orig_lev):
                    api_request(
                        "PATCH",
                        "/api/v1/user/leverage",
                        api_key=api_key,
                        body={"market": mkt, "leverage": orig_lev},
                    )
                    restored_levs += 1

    print(
        f"Cleanup: cancelled all open orders, disabled dead-man's switch, "
        f"closed {closed_count} open position(s), restored_description={restored_desc}, "
        f"restored_leverages={restored_levs}.",
        flush=True,
    )


def cmd_snapshot_before(state_file: Path) -> None:
    creds = _load_ci_credentials(require_stark=False)
    api_key = creds["api_key"]

    balance_before, unfunded = _fetch_balance_equity(api_key)
    acct = _discover_account_context(api_key)
    leverages = _fetch_leverage_map(api_key)

    state = {
        "balance_before": str(balance_before),
        "unfunded": unfunded,
        "original_description": acct["description"],
        "original_leverages": leverages,
    }
    state_file.parent.mkdir(parents=True, exist_ok=True)
    state_file.write_text(json.dumps(state, separators=(",", ":")), encoding="utf-8")

    print(f"balance_before={balance_before:.6f} USDC", flush=True)

    allow_pay = should_allow_pay(balance_before)
    if not allow_pay:
        print(
            f"::warning::Testnet account balance ({balance_before:.6f} USDC) is below "
            f"{MIN_PAY_BALANCE_USDC:.0f} USDC; paying tests will not begin until topped up.",
            flush=True,
        )
    _write_github_output("allow_pay", "true" if allow_pay else "false")


def cmd_verify_after(state_file: Path) -> None:
    creds = _load_ci_credentials(require_stark=False)
    api_key = creds["api_key"]

    if not state_file.is_file():
        raise RuntimeError(f"Pre-run state file missing: {state_file}")
    saved = json.loads(state_file.read_text(encoding="utf-8"))
    balance_before = Decimal(str(saved["balance_before"]))
    orig_desc = str(saved.get("original_description", ""))
    orig_levs = dict(saved.get("original_leverages") or {})

    balance_after, _ = _fetch_balance_equity(api_key)
    positions = api_get_data("/api/v1/user/positions", api_key=api_key) or []
    orders = api_get_data("/api/v1/user/orders", api_key=api_key) or []
    acct = _discover_account_context(api_key)
    cur_levs = _fetch_leverage_map(api_key)

    spent, violations = evaluate_post_run_state(
        balance_before=balance_before,
        balance_after=balance_after,
        open_positions=positions,
        open_orders=orders,
        original_description=orig_desc,
        current_description=acct["description"],
        original_leverages=orig_levs,
        current_leverages=cur_levs,
    )

    print(
        f"balance_before={balance_before:.6f} USDC | "
        f"balance_after={balance_after:.6f} USDC | "
        f"spent={spent:.6f} USDC",
        flush=True,
    )

    if violations:
        for item in violations:
            print(f"::error::Post-run invariant failed: {item}", file=sys.stderr, flush=True)
        sys.exit(1)

    print(
        f"Post-run verification passed: balance within {MAX_ALLOWED_SPEND_USDC:.1f} USDC cap "
        f"and account state clean.",
        flush=True,
    )


def cmd_sign(op: str, params_json: str, ephemeral: bool) -> None:
    params = json.loads(params_json) if params_json else {}
    if not isinstance(params, dict):
        raise ValueError("--params-json must decode to a JSON object")

    if op in ("resting_order", "ioc_order", "rfq_order"):
        market_name = str(params.get("market", "BTC-USD")).strip() or "BTC-USD"
        mkt_raw = _fetch_market_raw(market_name)
        tc = mkt_raw["tradingConfig"]
        stats = mkt_raw["marketStats"]
        ref_price = _market_ref_price(mkt_raw)
        min_order_size = Decimal(str(tc["minOrderSize"]))
        min_price_change = Decimal(str(tc["minPriceChange"]))
        limit_price_floor = Decimal(str(tc.get("limitPriceFloor", "0.05")))
        market_info = {
            "is_rfq": bool(mkt_raw.get("isRfq", False)),
            "min_order_size": min_order_size,
            "ref_price": ref_price,
            "limit_price_floor": limit_price_floor,
        }

        if op in ("resting_order", "rfq_order") and "price" not in params:
            safe_price = compute_safe_post_only_buy_price(
                bid_price=Decimal(str(stats.get("bidPrice", "0"))),
                ask_price=Decimal(str(stats.get("askPrice", "0"))),
                mark_price=Decimal(str(stats.get("markPrice", "0"))),
                last_price=Decimal(str(stats.get("lastPrice", "0"))),
                limit_price_floor=limit_price_floor,
                min_price_change=min_price_change,
            )
            params["price"] = str(safe_price)
        if "qty" not in params:
            params["qty"] = str(min_order_size)

        validate_sign_request(op=op, ephemeral=ephemeral, params=params, market_info=market_info)

        domain = _fetch_starknet_domain()
        if op == "rfq_order":
            eph_priv, eph_pub = _make_ephemeral_stark_keypair()
            payload = _sign_order_payload(
                market_raw=mkt_raw,
                starknet_domain=domain,
                vault_id=NONEXISTENT_VAULT_ID,
                private_key=eph_priv,
                public_key=eph_pub,
                api_key="ephemeral",
                side_str="BUY",
                qty=Decimal(str(params["qty"])),
                price=Decimal(str(params["price"])),
                post_only=True,
                tif_str="GTT",
                reduce_only=False,
                expire_secs=int(params.get("expire_secs", 300)),
                external_id_prefix="xtencurl-ci-rfq-refuse",
            )
        else:
            creds = _load_ci_credentials(require_stark=True)
            acct = _discover_account_context(creds["api_key"])
            vault_id = int(creds.get("vault_id", acct["vault_id"]))
            pub_key = creds.get("public_key", acct["l2_key"])
            payload = _sign_order_payload(
                market_raw=mkt_raw,
                starknet_domain=domain,
                vault_id=vault_id,
                private_key=creds["private_key"],
                public_key=pub_key,
                api_key=creds["api_key"],
                side_str=str(params.get("side", "BUY")).upper(),
                qty=Decimal(str(params["qty"])),
                price=Decimal(str(params["price"])),
                post_only=bool(params.get("post_only", op == "resting_order")),
                tif_str=str(params.get("time_in_force", "GTT" if op == "resting_order" else "IOC")).upper(),
                reduce_only=bool(params.get("reduce_only", False)),
                expire_secs=int(params.get("expire_secs", MAX_ORDER_EXPIRY_SECS if op == "resting_order" else 120)),
                external_id_prefix="xtencurl-ci-rest" if op == "resting_order" else "xtencurl-ci-ioc",
            )
        print(json.dumps(payload, separators=(",", ":")), flush=True)
        return

    if op == "transfer":
        creds = _load_ci_credentials(require_stark=False)
        acct = _discover_account_context(creds["api_key"])
        params.setdefault("from_account", acct["account_id"])
        params.setdefault("from_vault", acct["vault_id"])
        params.setdefault("to_account", NONEXISTENT_ACCOUNT_ID)
        params.setdefault("to_vault", NONEXISTENT_VAULT_ID)
        params.setdefault("amount", str(REFUSAL_AMOUNT_USDC))
        validate_sign_request(op=op, ephemeral=ephemeral, params=params)

        from fast_stark_crypto import get_transfer_msg_hash, sign as stark_sign
        from x10.utils.nonce import generate_nonce

        domain = _fetch_starknet_domain()
        mkt_raw = _fetch_market_raw("BTC-USD")
        collateral_id = str(mkt_raw["l2Config"]["collateralId"])
        collateral_res = int(mkt_raw["l2Config"]["collateralResolution"])
        stark_amount = int(Decimal(str(params["amount"])) * collateral_res)

        eph_priv_hex, eph_pub_hex = _make_ephemeral_stark_keypair()
        eph_priv_int = int(eph_priv_hex, 16)
        eph_pub_int = int(eph_pub_hex, 16)
        nonce = generate_nonce()
        exp_ts = int(time.time()) + 21 * 86400

        msg_hash = get_transfer_msg_hash(
            recipient_position_id=int(params["to_vault"]),
            sender_position_id=int(params["from_vault"]),
            collateral_id=int(collateral_id, 16),
            amount=stark_amount,
            expiration=exp_ts,
            salt=nonce,
            user_public_key=eph_pub_int,
            domain_name=domain.name,
            domain_version=domain.version,
            domain_chain_id=domain.chain_id,
            domain_revision=domain.revision,
        )
        sig_r, sig_s = stark_sign(private_key=eph_priv_int, msg_hash=msg_hash)

        payload = {
            "fromVault": int(params["from_vault"]),
            "fromAccount": int(params["from_account"]),
            "toVault": int(params["to_vault"]),
            "toAccount": int(params["to_account"]),
            "amount": str(params["amount"]),
            "transferredAsset": "USD",
            "settlement": {
                "amount": stark_amount,
                "assetId": collateral_id,
                "expirationTimestamp": exp_ts,
                "nonce": nonce,
                "receiverPositionId": int(params["to_vault"]),
                "receiverPublicKey": eph_pub_hex,
                "senderPositionId": int(params["from_vault"]),
                "senderPublicKey": eph_pub_hex,
                "signature": {
                    "r": hex(sig_r),
                    "s": hex(sig_s),
                },
            },
        }
        print(json.dumps(payload, separators=(",", ":")), flush=True)
        return

    if op == "withdrawal":
        creds = _load_ci_credentials(require_stark=False)
        acct = _discover_account_context(creds["api_key"])
        params.setdefault("amount", str(REFUSAL_AMOUNT_USDC))
        params.setdefault("expiration_offset_secs", 60)
        params.setdefault("recipient", BURN_STARK_RECIPIENT)
        validate_sign_request(op=op, ephemeral=ephemeral, params=params)

        from fast_stark_crypto import get_withdrawal_msg_hash, sign as stark_sign
        from x10.utils.nonce import generate_nonce

        domain = _fetch_starknet_domain()
        mkt_raw = _fetch_market_raw("BTC-USD")
        collateral_id = str(mkt_raw["l2Config"]["collateralId"])
        collateral_res = int(mkt_raw["l2Config"]["collateralResolution"])
        stark_amount = int(Decimal(str(params["amount"])) * collateral_res)

        eph_priv_hex, eph_pub_hex = _make_ephemeral_stark_keypair()
        eph_priv_int = int(eph_priv_hex, 16)
        eph_pub_int = int(eph_pub_hex, 16)
        nonce = generate_nonce()
        exp_ts = int(time.time()) + int(params["expiration_offset_secs"])
        recipient = str(params["recipient"])

        msg_hash = get_withdrawal_msg_hash(
            recipient_hex=recipient,
            position_id=int(acct["vault_id"]),
            collateral_id=int(collateral_id, 16),
            amount=stark_amount,
            expiration=exp_ts,
            salt=nonce,
            user_public_key=eph_pub_int,
            domain_name=domain.name,
            domain_version=domain.version,
            domain_chain_id=domain.chain_id,
            domain_revision=domain.revision,
        )
        sig_r, sig_s = stark_sign(private_key=eph_priv_int, msg_hash=msg_hash)

        payload = {
            "accountId": int(acct["account_id"]),
            "amount": str(params["amount"]),
            "settlement": {
                "recipient": recipient,
                "positionId": int(acct["vault_id"]),
                "collateralId": collateral_id,
                "amount": stark_amount,
                "expiration": {"seconds": exp_ts},
                "salt": nonce,
                "signature": {
                    "r": hex(sig_r),
                    "s": hex(sig_s),
                },
            },
            "chainId": "STRK",
            "asset": "USD",
        }
        print(json.dumps(payload, separators=(",", ":")), flush=True)
        return

    raise ValueError(f"Unhandled signing op `{op}`")


class MintTestnetOrderSelfTest(unittest.TestCase):
    SAMPLE_MARKET = {
        "is_rfq": False,
        "min_order_size": Decimal("0.0001"),
        "ref_price": Decimal("50000"),
        "limit_price_floor": Decimal("0.05"),
    }

    def test_unknown_op_rejected(self) -> None:
        with self.assertRaises(ValueError):
            validate_sign_request(op="drain_wallet", ephemeral=True, params={})

    def test_ephemeral_only_ops_rejected_without_ephemeral_flag(self) -> None:
        for op in sorted(EPHEMERAL_ONLY_OPS):
            with self.assertRaises(ValueError, msg=f"{op} must reject non-ephemeral"):
                validate_sign_request(
                    op=op,
                    ephemeral=False,
                    params={},
                    market_info=self.SAMPLE_MARKET,
                )

    def test_ci_ops_rejected_with_ephemeral_flag(self) -> None:
        for op in sorted(CI_ALLOWED_OPS):
            with self.assertRaises(ValueError, msg=f"{op} must reject ephemeral"):
                validate_sign_request(
                    op=op,
                    ephemeral=True,
                    params={},
                    market_info=self.SAMPLE_MARKET,
                )

    def test_resting_order_guard(self) -> None:
        good = {
            "side": "BUY",
            "post_only": True,
            "time_in_force": "GTT",
            "expire_secs": 600,
            "qty": "0.0001",
            "price": "49000",
        }
        validate_sign_request(
            op="resting_order", ephemeral=False, params=good, market_info=self.SAMPLE_MARKET
        )
        # Non-post-only rejected.
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="resting_order",
                ephemeral=False,
                params={**good, "post_only": False},
                market_info=self.SAMPLE_MARKET,
            )
        # Expiry > 10m rejected.
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="resting_order",
                ephemeral=False,
                params={**good, "expire_secs": 601},
                market_info=self.SAMPLE_MARKET,
            )
        # Size larger than min_order_size rejected.
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="resting_order",
                ephemeral=False,
                params={**good, "qty": "0.001"},
                market_info=self.SAMPLE_MARKET,
            )
        # Price too close to ref_price rejected.
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="resting_order",
                ephemeral=False,
                params={**good, "price": "49900"},
                market_info=self.SAMPLE_MARKET,
            )

    def test_ioc_order_guard(self) -> None:
        good = {
            "side": "BUY",
            "post_only": False,
            "time_in_force": "IOC",
            "expire_secs": 120,
            "qty": "0.0001",
            "price": "50000",
            "reduce_only": False,
        }
        validate_sign_request(
            op="ioc_order", ephemeral=False, params=good, market_info=self.SAMPLE_MARKET
        )
        # Exceeding $25 notional cap rejected.
        big_market = {**self.SAMPLE_MARKET, "min_order_size": Decimal("0.001")}
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="ioc_order",
                ephemeral=False,
                params={**good, "qty": "0.001"},
                market_info=big_market,
            )
        # Non-IOC TIF rejected.
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="ioc_order",
                ephemeral=False,
                params={**good, "time_in_force": "GTT"},
                market_info=self.SAMPLE_MARKET,
            )

    def test_rfq_order_guard(self) -> None:
        good = {
            "post_only": True,
            "time_in_force": "GTT",
            "expire_secs": 300,
            "qty": "0.0001",
            "price": "49000",
        }
        validate_sign_request(
            op="rfq_order", ephemeral=True, params=good, market_info=self.SAMPLE_MARKET
        )
        rfq_market = {**self.SAMPLE_MARKET, "is_rfq": True}
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="rfq_order", ephemeral=True, params=good, market_info=rfq_market
            )

    def test_transfer_guard_enforces_small_amount_and_nonexistent_target(self) -> None:
        good = {
            "from_account": 42,
            "from_vault": 100,
            "to_account": NONEXISTENT_ACCOUNT_ID,
            "to_vault": NONEXISTENT_VAULT_ID,
            "amount": "0.01",
        }
        validate_sign_request(op="transfer", ephemeral=True, params=good)
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="transfer", ephemeral=True, params={**good, "amount": "1.00"}
            )
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="transfer", ephemeral=True, params={**good, "to_account": 43}
            )

    def test_withdrawal_guard_enforces_0_01_short_expiry_burn_recipient(self) -> None:
        good = {
            "amount": "0.01",
            "expiration_offset_secs": 60,
            "recipient": BURN_STARK_RECIPIENT,
        }
        validate_sign_request(op="withdrawal", ephemeral=True, params=good)
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="withdrawal", ephemeral=True, params={**good, "amount": "0.10"}
            )
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="withdrawal",
                ephemeral=True,
                params={**good, "expiration_offset_secs": 15 * 86400},
            )
        with self.assertRaises(ValueError):
            validate_sign_request(
                op="withdrawal",
                ephemeral=True,
                params={**good, "recipient": "0xdeadbeef"},
            )

    def test_compute_safe_post_only_buy_price(self) -> None:
        px = compute_safe_post_only_buy_price(
            bid_price=Decimal("0"),
            ask_price=Decimal("0"),
            mark_price=Decimal("50000"),
            last_price=Decimal("0"),
            limit_price_floor=Decimal("0.05"),
            min_price_change=Decimal("0.1"),
        )
        self.assertLess(px, Decimal("49500"))
        self.assertGreater(px, Decimal("47500"))

    def test_post_run_invariants_and_redaction(self) -> None:
        self.assertFalse(should_allow_pay(Decimal("99.99")))
        self.assertTrue(should_allow_pay(Decimal("100.00")))

        spent, violations = evaluate_post_run_state(
            balance_before=Decimal("500.00"),
            balance_after=Decimal("499.95"),
            open_positions=[],
            open_orders=[],
            original_description="ci",
            current_description="ci",
            original_leverages={"BTC-USD": "10"},
            current_leverages={"BTC-USD": "10.00"},
        )
        self.assertEqual(spent, Decimal("0.05"))
        self.assertEqual(violations, [])

        _, bad = evaluate_post_run_state(
            balance_before=Decimal("500.00"),
            balance_after=Decimal("498.50"),
            open_positions=[{"market": "BTC-USD", "size": "0.001"}],
            open_orders=[{"market": "BTC-USD"}],
            original_description="orig",
            current_description="mutated",
            original_leverages={"BTC-USD": "10"},
            current_leverages={"BTC-USD": "5"},
        )
        self.assertEqual(len(bad), 5)

        redacted = redact_sensitive("secret=abc123 vault=98765", ["abc123", "98765"])
        self.assertNotIn("abc123", redacted)
        self.assertNotIn("98765", redacted)


def main() -> None:
    parser = argparse.ArgumentParser(description="Guarded Extended Testnet CI helper")
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="Run offline safety-guard unit tests and exit",
    )
    sub = parser.add_subparsers(dest="command")

    p_clean = sub.add_parser("cleanup", help="Cancel orders, disable DMS, close positions, restore settings")
    p_clean.add_argument("--state-file", type=Path, default=None)

    p_snap = sub.add_parser("snapshot-before", help="Snapshot pre-run balance and settings")
    p_snap.add_argument("--state-file", type=Path, required=True)

    p_ver = sub.add_parser("verify-after", help="Verify <= 1.0 USDC spend and clean post-run state")
    p_ver.add_argument("--state-file", type=Path, required=True)

    p_sign = sub.add_parser("sign", help="Emit a guarded signed JSON payload on stdout")
    p_sign.add_argument("--op", required=True)
    p_sign.add_argument("--params-json", default="{}")
    p_sign.add_argument("--ephemeral", action="store_true")

    args = parser.parse_args()
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(MintTestnetOrderSelfTest)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        sys.exit(0 if result.wasSuccessful() else 1)

    if args.command == "cleanup":
        cmd_cleanup(args.state_file)
    elif args.command == "snapshot-before":
        cmd_snapshot_before(args.state_file)
    elif args.command == "verify-after":
        cmd_verify_after(args.state_file)
    elif args.command == "sign":
        cmd_sign(args.op, args.params_json, args.ephemeral)
    else:
        parser.print_help(sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        secrets_to_mask = [
            os.environ.get(k, "")
            for k in (
                "XTENCURL_TESTNET_API_KEY",
                "XTENCURL_TESTNET_STARK_PRIVATE_KEY",
                "XTENCURL_TESTNET_STARK_PUBLIC_KEY",
                "XTENCURL_TESTNET_VAULT_ID",
            )
        ]
        safe_msg = redact_sensitive(f"{type(exc).__name__}: {exc}", secrets_to_mask)
        print(f"ERROR: {safe_msg}", file=sys.stderr, flush=True)
        sys.exit(1)
