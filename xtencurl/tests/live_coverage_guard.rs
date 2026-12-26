//! Offline regression guard verifying every concrete `HttpOperation` in `xtencurl-proto` is
//! classified into exactly one of three disjoint buckets — called live without an account
//! (`LIVE_PUBLIC_READ_OPS`), requires an account (`ACCOUNT_REQUIRED_OPS`), or explicitly excluded
//! with a non-empty reason (`EXCLUDED_OPS`) — and that Tier 0 tests in `tests/live_wire.rs`
//! exercise every public read and never call account-requiring or excluded operations.

#![cfg(all(feature = "std", not(miri)))]

use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  path::{Path, PathBuf},
};

/// Unauthenticated public read operations exercised in `tests/live_wire.rs`
/// (`tier0_public_rest_strict_serde`, `tier0_public_rest_strict_serde_async`, and
/// `pick_active_perp_market`) without any account credentials or signing keys.
const LIVE_PUBLIC_READ_OPS: &[&str] = &[
  "GetAssetPrice",
  "GetAssets",
  "GetBuilderDashboard",
  "GetCandles",
  "GetExchangeSettings",
  "GetFundingHistory",
  "GetInterestRateCurves",
  "GetLatestInterestRateCurves",
  "GetMarketStats",
  "GetMarkets",
  "GetMarketsStats",
  "GetOpenInterests",
  "GetOrderBook",
  "GetPublicTrades",
  "GetStarknetConfig",
  "GetSystemStatus",
  "GetVaultPerformance",
  "GetVaultSummary",
];

/// Authenticated read operations requiring an account `X-Api-Key` header (all return HTTP 401
/// with an empty body without credentials on both Mainnet and Testnet).
const ACCOUNT_REQUIRED_OPS: &[&str] = &[
  "GetAccountInfo",
  "GetAccountTrades",
  "GetAccounts",
  "GetAssetOperations",
  "GetBalance",
  "GetBridgeConfig",
  "GetBridgeQuote",
  "GetBuilderTrades",
  "GetLeverage",
  "GetOpenOrders",
  "GetOrderById",
  "GetOrdersByExternalId",
  "GetOrdersHistory",
  "GetPositions",
  "GetPositionsHistory",
  "GetRebatesStats",
  "GetSpotBalances",
  "GetTradingFees",
  "GetUserFundingHistory",
];

/// Mutating operations intentionally excluded from Tier 0 public reads, each with a non-empty
/// reason.
const EXCLUDED_OPS: &[(&str, &str)] = &[
  (
    "CancelOrderByExternalId",
    "mutating authenticated DELETE /api/v1/user/order?externalId=...: cancels a live order (exercised only in Tier 2 testnet-live.yml)",
  ),
  (
    "CancelOrderById",
    "mutating authenticated DELETE /api/v1/user/order/{id}: cancels a live order",
  ),
  (
    "CommitBridgeQuote",
    "mutating authenticated POST /api/v1/user/bridge/quote?id=...: commits a fast-bridge withdrawal quote",
  ),
  (
    "CreateTransfer",
    "mutating signed POST /api/v1/user/transfer: transfers collateral between sub-accounts",
  ),
  (
    "CreateWithdrawal",
    "mutating signed POST /api/v1/user/withdrawal: initiates a Starknet/Arc or bridge withdrawal",
  ),
  (
    "MassCancelOrders",
    "mutating authenticated POST /api/v1/user/order/massCancel: cancels open orders (exercised only in Tier 1/2 testnet-live.yml)",
  ),
  (
    "PlaceOrder",
    "mutating signed POST /api/v1/user/order: places a live order (exercised only in Tier 2 testnet-live.yml)",
  ),
  (
    "PlaceRfqOrder",
    "mutating signed POST /api/v1/user/order/rfq: submits a signed RFQ order",
  ),
  (
    "SetDeadMansSwitch",
    "mutating authenticated POST /api/v1/user/deadmanswitch: modifies account cancel-on-disconnect timer (exercised only in Tier 1 testnet-live.yml)",
  ),
  (
    "UpdateAccountInfo",
    "mutating authenticated PATCH /api/v1/user/account/info: modifies account metadata",
  ),
  (
    "UpdateLeverage",
    "mutating authenticated PATCH /api/v1/user/leverage: changes per-market leverage",
  ),
];

/// Excluded mutating operations that are intentionally exercised inside the dedicated
/// secret-gated `tier1_*` / `tier2_*` tests in `tests/live_wire.rs` (run only by
/// `.github/workflows/testnet-live.yml`, never by Tier 0 public checks).
const TESTNET_LIVE_MUTATION_OPS: &[&str] = &[
  "CancelOrderByExternalId",
  "MassCancelOrders",
  "PlaceOrder",
  "SetDeadMansSwitch",
];

#[derive(Debug, PartialEq, Eq)]
enum Tok {
  Ident(String),
  Punct(char),
}

fn is_ident_start(b: u8) -> bool {
  b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
  b.is_ascii_alphanumeric() || b == b'_'
}

/// Tokenizes Rust source into identifiers and single-character punctuation while stripping line
/// comments, nested block comments, normal/byte/raw string literals, and char literals.
fn tokenize(src: &str) -> Vec<Tok> {
  let bytes = src.as_bytes();
  let mut out = Vec::new();
  let mut i = 0usize;

  while i < bytes.len() {
    let b = bytes[i];

    if b.is_ascii_whitespace() {
      i += 1;
      continue;
    }

    // Line comment
    if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
      i += 2;
      while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
      }
      continue;
    }

    // Nested block comment
    if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
      i += 2;
      let mut depth = 1usize;
      while i < bytes.len() && depth > 0 {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
          depth += 1;
          i += 2;
        } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
          depth -= 1;
          i += 2;
        } else {
          i += 1;
        }
      }
      continue;
    }

    // Raw string literal: r"...", r#"..."#, br#"..."#, cr#"..."#
    if let Some(after_raw) = try_skip_raw_string(bytes, i) {
      i = after_raw;
      continue;
    }

    // Byte / C string literal: b"...", c"..."
    if matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'"') {
      i = skip_quoted_string(bytes, i + 1);
      continue;
    }

    // Normal string literal
    if b == b'"' {
      i = skip_quoted_string(bytes, i);
      continue;
    }

    // Byte char literal: b'...'
    if b == b'b' && bytes.get(i + 1) == Some(&b'\'') {
      i = skip_char_literal(src, i + 1);
      continue;
    }

    // Char literal vs lifetime ('a)
    if b == b'\'' {
      if let Some(after_char) = try_skip_char_literal(src, i) {
        i = after_char;
      } else {
        out.push(Tok::Punct('\''));
        i += 1;
      }
      continue;
    }

    // Identifier
    if is_ident_start(b) {
      let start = i;
      i += 1;
      while i < bytes.len() && is_ident_continue(bytes[i]) {
        i += 1;
      }
      out.push(Tok::Ident(src[start..i].to_owned()));
      continue;
    }

    // Non-ASCII character
    if !b.is_ascii() {
      if let Some(ch) = src[i..].chars().next() {
        i += ch.len_utf8();
      } else {
        i += 1;
      }
      continue;
    }

    out.push(Tok::Punct(char::from(b)));
    i += 1;
  }

  out
}

fn try_skip_raw_string(bytes: &[u8], start: usize) -> Option<usize> {
  let r_pos = match bytes[start] {
    b'r' => start,
    b'b' | b'c' if bytes.get(start + 1) == Some(&b'r') => start + 1,
    _ => return None,
  };
  let mut j = r_pos + 1;
  while bytes.get(j) == Some(&b'#') {
    j += 1;
  }
  if bytes.get(j) != Some(&b'"') {
    return None;
  }
  let hashes = j - (r_pos + 1);
  j += 1;
  while j < bytes.len() {
    if bytes[j] == b'"' {
      let mut matched = 0usize;
      while matched < hashes && bytes.get(j + 1 + matched) == Some(&b'#') {
        matched += 1;
      }
      if matched == hashes {
        return Some(j + 1 + hashes);
      }
    }
    j += 1;
  }
  Some(bytes.len())
}

fn skip_quoted_string(bytes: &[u8], quote_pos: usize) -> usize {
  let mut i = quote_pos + 1;
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      i = (i + 2).min(bytes.len());
    } else if bytes[i] == b'"' {
      return i + 1;
    } else {
      i += 1;
    }
  }
  bytes.len()
}

fn try_skip_char_literal(src: &str, quote_pos: usize) -> Option<usize> {
  let bytes = src.as_bytes();
  let next = *bytes.get(quote_pos + 1)?;
  if next == b'\\' {
    return Some(skip_char_literal(src, quote_pos));
  }
  let ch = src[quote_pos + 1..].chars().next()?;
  let closing = quote_pos + 1 + ch.len_utf8();
  if bytes.get(closing) == Some(&b'\'') {
    Some(closing + 1)
  } else {
    None
  }
}

fn skip_char_literal(src: &str, quote_pos: usize) -> usize {
  let bytes = src.as_bytes();
  let mut i = quote_pos + 1;
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      i = (i + 2).min(bytes.len());
    } else if bytes[i] == b'\'' {
      return i + 1;
    } else {
      i += 1;
    }
  }
  bytes.len()
}

/// Skips balanced brackets (`<...>`) starting at `tokens[start] == open`.
fn skip_balanced(tokens: &[Tok], start: usize, open: char, close: char) -> Option<usize> {
  if tokens.get(start) != Some(&Tok::Punct(open)) {
    return None;
  }
  let mut depth = 1usize;
  let mut i = start + 1;
  while i < tokens.len() && depth > 0 {
    if tokens[i] == Tok::Punct(open) {
      depth += 1;
    } else if tokens[i] == Tok::Punct(close) {
      depth -= 1;
    }
    i += 1;
  }
  (depth == 0).then_some(i)
}

/// Extracts all concrete `impl [<...>] HttpOperation for <Name> [<...>] [where ...] {` type names
/// from Rust source, ignoring blanket reference impls (`impl<T: ...> HttpOperation for &T`).
fn extract_concrete_http_operations(src: &str) -> Vec<String> {
  let tokens = tokenize(src);
  let mut ops = Vec::new();
  let mut i = 0usize;

  while i < tokens.len() {
    if matches!(&tokens[i], Tok::Ident(id) if id == "impl") {
      let mut j = i + 1;
      if tokens.get(j) == Some(&Tok::Punct('<'))
        && let Some(after) = skip_balanced(&tokens, j, '<', '>')
      {
        j = after;
      }
      if matches!(tokens.get(j), Some(Tok::Ident(id)) if id == "HttpOperation")
        && matches!(tokens.get(j + 1), Some(Tok::Ident(id)) if id == "for")
        && let Some(Tok::Ident(op_name)) = tokens.get(j + 2)
      {
        let mut k = j + 3;
        if tokens.get(k) == Some(&Tok::Punct('<'))
          && let Some(after) = skip_balanced(&tokens, k, '<', '>')
        {
          k = after;
        }
        let is_body_or_where = match tokens.get(k) {
          Some(Tok::Punct('{')) => true,
          Some(Tok::Ident(w)) => w == "where",
          _ => false,
        };
        if is_body_or_where {
          ops.push(op_name.clone());
          i = k + 1;
          continue;
        }
      }
    }
    i += 1;
  }

  ops
}

/// Extracts `fn <name>(...) { ... }` identifier sets from Rust source, keyed by function name.
fn extract_fn_body_idents(src: &str) -> BTreeMap<String, BTreeSet<String>> {
  let tokens = tokenize(src);
  let mut result = BTreeMap::new();
  let mut i = 0usize;
  while i + 2 < tokens.len() {
    if matches!(&tokens[i], Tok::Ident(id) if id == "fn")
      && let Tok::Ident(fn_name) = &tokens[i + 1]
    {
      let mut j = i + 2;
      while j < tokens.len() && tokens[j] != Tok::Punct('{') && tokens[j] != Tok::Punct(';') {
        j += 1;
      }
      if tokens.get(j) == Some(&Tok::Punct('{')) {
        let mut depth = 1usize;
        let mut k = j + 1;
        let mut idents = BTreeSet::new();
        while k < tokens.len() && depth > 0 {
          match &tokens[k] {
            Tok::Punct('{') => depth += 1,
            Tok::Punct('}') => depth -= 1,
            Tok::Ident(id) => {
              idents.insert(id.clone());
            }
            Tok::Punct(_) => {}
          }
          k += 1;
        }
        result.insert(fn_name.clone(), idents);
        i = k;
        continue;
      }
    }
    i += 1;
  }
  result
}

fn collect_proto_src_files(dir: &Path, out: &mut Vec<PathBuf>) {
  let entries =
    fs::read_dir(dir).unwrap_or_else(|err| panic!("failed to read {}: {err}", dir.display()));
  for entry in entries {
    let path = entry
      .unwrap_or_else(|err| panic!("failed to read entry in {}: {err}", dir.display()))
      .path();
    if path.is_dir() {
      collect_proto_src_files(&path, out);
    } else if path.extension().is_some_and(|ext| ext == "rs")
      && path.file_name().is_none_or(|name| name != "tests.rs")
    {
      out.push(path);
    }
  }
}

#[test]
fn scanner_self_test_handles_generics_comments_strings_and_blanket_impls() {
  let sample = r###"
    // impl HttpOperation for FakeLineComment { }
    /* outer /* impl HttpOperation for FakeNestedBlock { } */ */
    const RAW: &str = r#"impl HttpOperation for FakeRawString { }"#;
    const STR: &str = "impl HttpOperation for FakeString { \"escaped\" }";
    impl<T: HttpOperation + ?Sized> HttpOperation for &T {}
    impl HttpOperation for DirectOp {}
    impl HttpOperation for LifetimeOp<'_> {}
    impl<A> HttpOperation for GenericOp<A> where A: Copy {}

    fn sample_tier<'a>(x: &'a str) {
      let _brace = '{';
      let _esc = '\'';
      let _s = "FakeInString";
      // FakeInComment
      let _ = (x, DirectOp);
    }
  "###;

  assert_eq!(
    extract_concrete_http_operations(sample),
    vec![
      String::from("DirectOp"),
      String::from("LifetimeOp"),
      String::from("GenericOp"),
    ]
  );

  let fns = extract_fn_body_idents(sample);
  let body = fns.get("sample_tier").expect("sample_tier extracted");
  assert!(body.contains("DirectOp"));
  assert!(!body.contains("LifetimeOp"));
  assert!(!body.contains("FakeInString"));
  assert!(!body.contains("FakeInComment"));
}

#[test]
fn every_http_operation_is_classified_and_exercised_in_live_wire() {
  let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
  let workspace_root = crate_dir
    .parent()
    .expect("xtencurl crate lives under workspace root");
  let proto_src_dir = workspace_root.join("xtencurl-proto").join("src");
  assert!(
    proto_src_dir.is_dir(),
    "expected xtencurl-proto src directory at {}",
    proto_src_dir.display()
  );

  // 1. Discover every concrete HttpOperation across xtencurl-proto/src/**/*.rs.
  let mut proto_files = Vec::new();
  collect_proto_src_files(&proto_src_dir, &mut proto_files);
  proto_files.sort();
  assert!(!proto_files.is_empty(), "no .rs files found in proto_src");

  let mut discovered = BTreeSet::new();
  for path in &proto_files {
    let src = fs::read_to_string(path)
      .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    for op in extract_concrete_http_operations(&src) {
      assert!(
        discovered.insert(op.clone()),
        "duplicate HttpOperation discovered for `{op}`"
      );
    }
  }
  assert!(
    discovered.len() >= 48,
    "expected at least 48 HttpOperation impls, discovered {}",
    discovered.len()
  );

  // 2. Verify all three buckets are duplicate-free, pairwise disjoint, have non-empty exclusion
  //    reasons, and partition `discovered` exactly (no missing ops, no stale names).
  let mut live_set = BTreeSet::new();
  for &op in LIVE_PUBLIC_READ_OPS {
    assert!(
      live_set.insert(op.to_owned()),
      "duplicate entry `{op}` in LIVE_PUBLIC_READ_OPS"
    );
  }

  let mut account_set = BTreeSet::new();
  for &op in ACCOUNT_REQUIRED_OPS {
    assert!(
      account_set.insert(op.to_owned()),
      "duplicate entry `{op}` in ACCOUNT_REQUIRED_OPS"
    );
    assert!(
      !live_set.contains(op),
      "`{op}` listed in both LIVE_PUBLIC_READ_OPS and ACCOUNT_REQUIRED_OPS"
    );
  }

  let mut excluded_set = BTreeSet::new();
  for &(op, reason) in EXCLUDED_OPS {
    assert!(
      !reason.trim().is_empty(),
      "excluded operation `{op}` must carry a non-empty reason"
    );
    assert!(
      excluded_set.insert(op.to_owned()),
      "duplicate entry `{op}` in EXCLUDED_OPS"
    );
    assert!(
      !live_set.contains(op),
      "`{op}` listed in both LIVE_PUBLIC_READ_OPS and EXCLUDED_OPS"
    );
    assert!(
      !account_set.contains(op),
      "`{op}` listed in both ACCOUNT_REQUIRED_OPS and EXCLUDED_OPS"
    );
  }

  let mut classified = BTreeSet::new();
  classified.extend(live_set.iter().cloned());
  classified.extend(account_set.iter().cloned());
  classified.extend(excluded_set.iter().cloned());

  let missing: Vec<&String> = discovered.difference(&classified).collect();
  let stale: Vec<&String> = classified.difference(&discovered).collect();
  assert!(
    missing.is_empty() && stale.is_empty(),
    "HttpOperation classification mismatch:\n  missing from lists: {missing:?}\n  stale in lists: {stale:?}"
  );

  // 3. Parse `xtencurl/tests/live_wire.rs` and assert:
  //    - every LIVE_PUBLIC_READ_OPS entry is referenced inside executable Tier 0 function bodies;
  //    - no ACCOUNT_REQUIRED_OPS or EXCLUDED_OPS entry is referenced in any Tier 0 function body;
  //    - excluded operations not delegated to the secret-gated Tier 1/2 suite never appear in
  //      tests/live_wire.rs at all.
  let live_wire_path = crate_dir.join("tests").join("live_wire.rs");
  let live_wire_src = fs::read_to_string(&live_wire_path)
    .unwrap_or_else(|err| panic!("failed to read {}: {err}", live_wire_path.display()));
  let fn_bodies = extract_fn_body_idents(&live_wire_src);

  assert!(
    fn_bodies.contains_key("tier0_public_rest_strict_serde"),
    "missing expected Tier 0 function `tier0_public_rest_strict_serde` in live_wire.rs"
  );

  let mut tier0_idents = BTreeSet::new();
  for (fn_name, idents) in &fn_bodies {
    if fn_name.starts_with("tier0_") || fn_name == "pick_active_perp_market" {
      tier0_idents.extend(idents.iter().cloned());
    }
  }

  let missing_in_tier0: Vec<&str> = LIVE_PUBLIC_READ_OPS
    .iter()
    .copied()
    .filter(|&op| !tier0_idents.contains(op))
    .collect();
  assert!(
    missing_in_tier0.is_empty(),
    "LIVE_PUBLIC_READ_OPS entries not referenced in Tier 0 live_wire.rs bodies: {missing_in_tier0:?}"
  );

  for &op in ACCOUNT_REQUIRED_OPS {
    assert!(
      !tier0_idents.contains(op),
      "account-requiring operation `{op}` must not be called in Tier 0 tests/live_wire.rs"
    );
  }

  let mut all_live_fn_idents = BTreeSet::new();
  for idents in fn_bodies.values() {
    all_live_fn_idents.extend(idents.iter().cloned());
  }

  for &(op, _) in EXCLUDED_OPS {
    assert!(
      !tier0_idents.contains(op),
      "excluded operation `{op}` must not be called in Tier 0 tests/live_wire.rs"
    );
    if !TESTNET_LIVE_MUTATION_OPS.contains(&op) {
      assert!(
        !all_live_fn_idents.contains(op),
        "excluded operation `{op}` must not be called in tests/live_wire.rs"
      );
    }
  }
}
