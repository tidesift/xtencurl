//! Offline regression guard verifying every concrete `HttpOperation` in `xtencurl-proto` is
//! classified into an exhaustive disjoint 4-way partition — **Read** (`PUBLIC_READ_OPS` +
//! `PRIVATE_READ_OPS`), **Do and undo** (`DO_AND_UNDO_OPS`), **Pay a little** (`PAY_A_LITTLE_OPS`),
//! and **Refused on purpose** (`REFUSED_ON_PURPOSE_OPS`), with an empty `LEFT_OUT_OPS` list — and
//! that each live test tier in `tests/live_wire.rs` exercises its assigned operations without
//! crossing tier boundaries.

#![cfg(all(feature = "std", not(miri)))]

use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  path::{Path, PathBuf},
};

/// Unauthenticated public read operations exercised in `tests/live_wire.rs` (`tier0_*` and
/// `pick_active_perp_market`) without any account credentials or signing keys.
const PUBLIC_READ_OPS: &[&str] = &[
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

/// Authenticated private read operations exercised strictly without mutations in
/// `tier1_testnet_private_read_strict_serde` (`testnet-live.yml`).
const PRIVATE_READ_OPS: &[&str] = &[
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

/// Reversible mutating operations exercised and undone immediately (plus restored in `if: always()`
/// cleanup) in `tier2_testnet_do_and_undo_and_refused_strict_serde`.
const DO_AND_UNDO_OPS: &[&str] = &[
  "CancelOrderByExternalId",
  "CancelOrderById",
  "MassCancelOrders",
  "SetDeadMansSwitch",
  "UpdateAccountInfo",
  "UpdateLeverage",
];

/// Small-cost paying operations exercised in `tier2_testnet_pay_a_little_strict_serde` (gated on
/// starting balance >= 100 USDC, hard cap <= 1.0 USDC spent, plus resting post-only limit orders
/// feeding the cancel checks in `tier2_testnet_do_and_undo_and_refused_strict_serde`).
const PAY_A_LITTLE_OPS: &[&str] = &["PlaceOrder"];

/// Operations that cannot be undone or carry lockout/withdrawal risk, exercised with well-formed
/// invalid targets (and ephemeral Stark keys / 0.01 USDC refusal amounts) in
/// `tier2_testnet_do_and_undo_and_refused_strict_serde` and asserted to return their documented
/// refusal error codes.
const REFUSED_ON_PURPOSE_OPS: &[&str] = &[
  "CommitBridgeQuote",
  "CreateTransfer",
  "CreateWithdrawal",
  "PlaceRfqOrder",
];

/// Operations explicitly left out of live verification (must remain empty unless approved by name).
const LEFT_OUT_OPS: &[(&str, &str)] = &[];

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

fn insert_disjoint(
  bucket_name: &'static str,
  entries: &[&str],
  seen: &mut BTreeMap<String, &'static str>,
) -> BTreeSet<String> {
  let mut bucket = BTreeSet::new();
  for &op in entries {
    assert!(
      bucket.insert(op.to_owned()),
      "duplicate entry `{op}` in {bucket_name}"
    );
    if let Some(prev) = seen.insert(op.to_owned(), bucket_name) {
      panic!("operation `{op}` listed in multiple buckets ({prev} and {bucket_name})");
    }
  }
  bucket
}

fn assert_left_out_empty(entries: &[(&str, &str)]) {
  assert!(
    entries.is_empty(),
    "LEFT_OUT_OPS must remain empty unless explicitly approved by name: {entries:?}"
  );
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
  assert_eq!(
    discovered.len(),
    48,
    "expected 48 concrete HttpOperation impls in xtencurl-proto, discovered {}",
    discovered.len()
  );

  // 2. Verify all 5 buckets (Read = public + private, Do-and-undo, Pay-a-little, Refused, Left-out)
  //    are duplicate-free, pairwise disjoint, and partition `discovered` exactly.
  assert_left_out_empty(LEFT_OUT_OPS);
  let mut seen: BTreeMap<String, &'static str> = BTreeMap::new();
  let public_set = insert_disjoint("PUBLIC_READ_OPS", PUBLIC_READ_OPS, &mut seen);
  let private_set = insert_disjoint("PRIVATE_READ_OPS", PRIVATE_READ_OPS, &mut seen);
  let do_undo_set = insert_disjoint("DO_AND_UNDO_OPS", DO_AND_UNDO_OPS, &mut seen);
  let pay_set = insert_disjoint("PAY_A_LITTLE_OPS", PAY_A_LITTLE_OPS, &mut seen);
  let refused_set = insert_disjoint("REFUSED_ON_PURPOSE_OPS", REFUSED_ON_PURPOSE_OPS, &mut seen);

  let classified: BTreeSet<String> = seen.keys().cloned().collect();
  let missing: Vec<&String> = discovered.difference(&classified).collect();
  let stale: Vec<&String> = classified.difference(&discovered).collect();
  assert!(
    missing.is_empty() && stale.is_empty(),
    "HttpOperation classification mismatch:\n  missing from lists: {missing:?}\n  stale in lists: {stale:?}"
  );

  // 3. Parse `xtencurl/tests/live_wire.rs` and assert strict tier coverage and isolation.
  let live_wire_path = crate_dir.join("tests").join("live_wire.rs");
  let live_wire_src = fs::read_to_string(&live_wire_path)
    .unwrap_or_else(|err| panic!("failed to read {}: {err}", live_wire_path.display()));
  let fn_bodies = extract_fn_body_idents(&live_wire_src);

  for required_fn in [
    "tier0_public_rest_strict_serde",
    "tier1_testnet_private_read_strict_serde",
    "tier2_testnet_do_and_undo_and_refused_strict_serde",
    "tier2_testnet_pay_a_little_strict_serde",
  ] {
    assert!(
      fn_bodies.contains_key(required_fn),
      "missing expected live test function `{required_fn}` in live_wire.rs"
    );
  }

  let mut tier0_idents = BTreeSet::new();
  let mut tier1_idents = BTreeSet::new();
  let mut tier2_do_refuse_idents = BTreeSet::new();
  let mut tier2_pay_idents = BTreeSet::new();

  for (fn_name, idents) in &fn_bodies {
    if fn_name.starts_with("tier0_") || fn_name == "pick_active_perp_market" {
      tier0_idents.extend(idents.iter().cloned());
    }
    if fn_name == "tier1_testnet_private_read_strict_serde" || fn_name.starts_with("run_tier1_") {
      tier1_idents.extend(idents.iter().cloned());
    }
    if fn_name == "tier2_testnet_do_and_undo_and_refused_strict_serde"
      || fn_name.starts_with("run_do_and_undo_")
      || fn_name.starts_with("run_refused_")
    {
      tier2_do_refuse_idents.extend(idents.iter().cloned());
    }
    if fn_name == "tier2_testnet_pay_a_little_strict_serde"
      || fn_name.starts_with("run_pay_a_little_")
    {
      tier2_pay_idents.extend(idents.iter().cloned());
    }
  }

  let missing_tier0: Vec<&String> = public_set
    .iter()
    .filter(|op| !tier0_idents.contains(*op))
    .collect();
  assert!(
    missing_tier0.is_empty(),
    "PUBLIC_READ_OPS missing from Tier 0 tests: {missing_tier0:?}"
  );

  for op in private_set
    .iter()
    .chain(do_undo_set.iter())
    .chain(pay_set.iter())
    .chain(refused_set.iter())
  {
    assert!(
      !tier0_idents.contains(op),
      "non-public operation `{op}` must not be called in Tier 0"
    );
  }

  let missing_tier1: Vec<&String> = private_set
    .iter()
    .filter(|op| !tier1_idents.contains(*op))
    .collect();
  assert!(
    missing_tier1.is_empty(),
    "PRIVATE_READ_OPS missing from Tier 1 test: {missing_tier1:?}"
  );

  for op in do_undo_set
    .iter()
    .chain(pay_set.iter())
    .chain(refused_set.iter())
  {
    assert!(
      !tier1_idents.contains(op),
      "mutating or refused operation `{op}` must not be called in read-only Tier 1"
    );
  }

  let missing_do_undo: Vec<&String> = do_undo_set
    .iter()
    .filter(|op| !tier2_do_refuse_idents.contains(*op))
    .collect();
  assert!(
    missing_do_undo.is_empty(),
    "DO_AND_UNDO_OPS missing from Tier 2 do-and-undo test: {missing_do_undo:?}"
  );

  let missing_refused: Vec<&String> = refused_set
    .iter()
    .filter(|op| !tier2_do_refuse_idents.contains(*op))
    .collect();
  assert!(
    missing_refused.is_empty(),
    "REFUSED_ON_PURPOSE_OPS missing from Tier 2 refused test: {missing_refused:?}"
  );

  let missing_pay: Vec<&String> = pay_set
    .iter()
    .filter(|op| !tier2_pay_idents.contains(*op))
    .collect();
  assert!(
    missing_pay.is_empty(),
    "PAY_A_LITTLE_OPS missing from Tier 2 pay-a-little test: {missing_pay:?}"
  );
}
