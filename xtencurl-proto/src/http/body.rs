//! Wire-ready HTTP request body and RFC 3986 percent-encoded query builder.

use core::fmt::{self, Write as _};
use std::{string::String, vec::Vec};

use vitrina::View;

/// Encoded HTTP request payload produced by an [`HttpOperation`](crate::http::HttpOperation).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum EncodedBody {
  /// Empty request body (used by `GET`, `DELETE`, and query-only `POST` endpoints).
  #[default]
  Empty,
  /// UTF-8 JSON object body (`Content-Type: application/json`).
  Json(Vec<u8>),
}

impl EncodedBody {
  /// Returns the raw payload bytes (empty slice for [`EncodedBody::Empty`]).
  #[inline]
  pub fn as_bytes(&self) -> &[u8] {
    match self {
      Self::Empty => &[],
      Self::Json(bytes) => bytes.as_slice(),
    }
  }

  /// Returns the `Content-Type` header value if this body carries a payload.
  #[inline]
  pub const fn content_type(&self) -> Option<&'static str> {
    match self {
      Self::Empty => None,
      Self::Json(_) => Some("application/json"),
    }
  }

  /// Consumes `self` and returns the owned payload bytes.
  #[inline]
  pub fn into_bytes(self) -> Vec<u8> {
    match self {
      Self::Empty => Vec::new(),
      Self::Json(bytes) => bytes,
    }
  }
}

/// Deterministic percent-encoded query-string builder supporting single and repeated parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryBuilder {
  buf: String,
  has_query: bool,
}

impl QueryBuilder {
  /// Starts a new query builder anchored at `path` (for example, `"/api/v1/info/markets"`).
  #[inline]
  pub fn new(path: &str) -> Self {
    let has_query = path.contains('?');
    Self {
      buf: String::from(path),
      has_query,
    }
  }

  fn push_sep(&mut self) {
    if self.has_query {
      self.buf.push('&');
    } else {
      self.buf.push('?');
      self.has_query = true;
    }
  }

  /// Appends a `key=value` parameter, percent-encoding both key and value.
  #[inline]
  pub fn push_str(&mut self, key: &str, value: &str) -> &mut Self {
    self.push_sep();
    percent_encode_into(&mut self.buf, key);
    self.buf.push('=');
    percent_encode_into(&mut self.buf, value);
    self
  }

  /// Appends a `key=value` parameter formatted via [`fmt::Display`].
  #[inline]
  pub fn push_display(&mut self, key: &str, value: impl fmt::Display) -> &mut Self {
    let mut rendered = String::new();
    let _ = write!(rendered, "{value}");
    self.push_str(key, rendered.as_str())
  }

  /// Appends `key=value` if `value` is `Some`.
  #[inline]
  pub fn push_opt_str(&mut self, key: &str, value: Option<&str>) -> &mut Self {
    if let Some(v) = value {
      self.push_str(key, v);
    }
    self
  }

  /// Appends `key=value` if `value` is `Some`, formatted via [`fmt::Display`].
  #[inline]
  pub fn push_opt_display<T: fmt::Display>(&mut self, key: &str, value: Option<T>) -> &mut Self {
    if let Some(v) = value {
      self.push_display(key, v);
    }
    self
  }

  /// Appends repeated `key=value` query pairs (used by Extended's `market`, `name`, `type`, and
  /// `status` array filters).
  #[inline]
  pub fn push_many_str<'a>(
    &mut self,
    key: &str,
    values: impl IntoIterator<Item = &'a str>,
  ) -> &mut Self {
    for value in values {
      self.push_str(key, value);
    }
    self
  }

  /// Appends repeated `key=value` query pairs formatted via [`fmt::Display`].
  #[inline]
  pub fn push_many_display<T: fmt::Display>(
    &mut self,
    key: &str,
    values: impl IntoIterator<Item = T>,
  ) -> &mut Self {
    for value in values {
      self.push_display(key, value);
    }
    self
  }

  /// Finishes building and returns the complete path-and-query string.
  #[inline]
  pub fn finish(self) -> String {
    self.buf
  }
}

/// Appends RFC 3986 percent-encoded `input` into `out`.
///
/// Unreserved bytes (`A-Z`, `a-z`, `0-9`, `-`, `.`, `_`, `~`) are written verbatim; every other
/// byte is emitted as `%XX` using uppercase hexadecimal digits.
pub(crate) fn percent_encode_into(out: &mut String, input: &str) {
  const HEX: &[u8; 16] = b"0123456789ABCDEF";
  for &byte in input.as_bytes() {
    if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
      out.push(char::from(byte));
    } else {
      out.push('%');
      out.push(char::from(HEX[usize::from(byte >> 4)]));
      out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
  }
}

/// Builds a path with one percent-encoded dynamic segment (`prefix + encoded(segment) + suffix`).
#[cfg(feature = "serde")]
pub(crate) fn path_with_segment(prefix: &str, segment: &str, suffix: &str) -> String {
  let mut out = String::with_capacity(prefix.len() + segment.len() + suffix.len());
  out.push_str(prefix);
  percent_encode_into(&mut out, segment);
  out.push_str(suffix);
  out
}
