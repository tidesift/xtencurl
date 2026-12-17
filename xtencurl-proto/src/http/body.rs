//! Wire-ready HTTP request body and RFC 3986 percent-encoded query builder backed by
//! `tidecurl_utils`.

use core::fmt;
use std::string::String;

pub use tidecurl_utils::EncodedBody;
#[cfg(feature = "serde")]
use tidecurl_utils::http::push_percent_encoded;

/// Deterministic percent-encoded query-string builder supporting single and repeated parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryBuilder {
  path: String,
  inner: tidecurl_utils::QueryBuilder,
}

impl QueryBuilder {
  /// Starts a new query builder anchored at `path` (for example, `"/api/v1/info/markets"`).
  #[inline]
  pub fn new(path: &str) -> Self {
    Self {
      path: String::from(path),
      inner: tidecurl_utils::QueryBuilder::new(),
    }
  }

  /// Appends a `key=value` parameter, percent-encoding both key and value.
  #[inline]
  pub fn push_str(&mut self, key: &str, value: &str) -> &mut Self {
    self.inner.push_str(key, value);
    self
  }

  /// Appends a `key=value` parameter formatted via [`fmt::Display`].
  #[inline]
  pub fn push_display(&mut self, key: &str, value: impl fmt::Display) -> &mut Self {
    self.inner.push_display(key, value);
    self
  }

  /// Appends `key=value` if `value` is `Some`.
  #[inline]
  pub fn push_opt_str(&mut self, key: &str, value: Option<&str>) -> &mut Self {
    if let Some(v) = value {
      self.inner.push_str(key, v);
    }
    self
  }

  /// Appends `key=value` if `value` is `Some`, formatted via [`fmt::Display`].
  #[inline]
  pub fn push_opt_display<T: fmt::Display>(&mut self, key: &str, value: Option<T>) -> &mut Self {
    if let Some(v) = value {
      self.inner.push_display(key, v);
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
      self.inner.push_str(key, value);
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
      self.inner.push_display(key, value);
    }
    self
  }

  /// Finishes building and returns the complete path-and-query string.
  #[inline]
  pub fn finish(self) -> String {
    self.inner.finish(self.path.as_str())
  }
}

/// Builds a path with one percent-encoded dynamic segment (`prefix + encoded(segment) + suffix`).
#[cfg(feature = "serde")]
pub(crate) fn path_with_segment(prefix: &str, segment: &str, suffix: &str) -> String {
  let mut out = String::with_capacity(prefix.len() + segment.len() + suffix.len());
  out.push_str(prefix);
  push_percent_encoded(&mut out, segment);
  out.push_str(suffix);
  out
}
