use core::fmt;

use serde::{
  Deserializer, Serializer,
  de::{Error, Visitor},
};

use crate::ids::{Nonce, VaultId};

fn parse_u32_str<E: Error>(value: &str) -> Result<u32, E> {
  value.parse::<u32>().map_err(|_| {
    E::custom(format_args!(
      "invalid unsigned 32-bit integer string `{value}`"
    ))
  })
}

struct U32StrOrNumVisitor;

impl Visitor<'_> for U32StrOrNumVisitor {
  type Value = u32;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a u32 integer or decimal string")
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    u32::try_from(value).map_err(|_| E::custom(format_args!("u32 out of range: {value}")))
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    u32::try_from(value).map_err(|_| E::custom(format_args!("u32 out of range: {value}")))
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    parse_u32_str(value)
  }
}

struct OptU32StrOrNumVisitor;

impl<'de> Visitor<'de> for OptU32StrOrNumVisitor {
  type Value = Option<u32>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an optional u32 integer or decimal string")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
    deserializer.deserialize_any(U32StrOrNumVisitor).map(Some)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    U32StrOrNumVisitor.visit_u64(value).map(Some)
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    U32StrOrNumVisitor.visit_i64(value).map(Some)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    U32StrOrNumVisitor.visit_str(value).map(Some)
  }
}

/// Serializes a `u32` as a decimal JSON string and deserializes from either a JSON string or integer.
pub(crate) mod u32_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &u32, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    deserializer.deserialize_any(U32StrOrNumVisitor)
  }
}

/// Optional variant of [`u32_str_or_num`].
pub(crate) mod opt_u32_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<u32>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.collect_str(v),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<u32>, D::Error> {
    deserializer.deserialize_option(OptU32StrOrNumVisitor)
  }
}

/// Serializes a [`VaultId`] as a JSON string (`"10001"`) and deserializes from either string or integer.
pub(crate) mod vault_id_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &VaultId,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<VaultId, D::Error> {
    deserializer
      .deserialize_any(U32StrOrNumVisitor)
      .map(VaultId::new)
  }
}

/// Serializes a [`VaultId`] as a JSON integer (`10001`) and deserializes from either integer or string.
pub(crate) mod vault_id_as_int {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &VaultId,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_u32(value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<VaultId, D::Error> {
    deserializer
      .deserialize_any(U32StrOrNumVisitor)
      .map(VaultId::new)
  }
}

/// Serializes a [`Nonce`] as a JSON string (`"12345"`) and deserializes from either string or integer.
pub(crate) mod nonce_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &Nonce, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Nonce, D::Error> {
    deserializer
      .deserialize_any(U32StrOrNumVisitor)
      .map(Nonce::new)
  }
}

/// Serializes a [`Nonce`] as a JSON integer (`12345`) and deserializes from either integer or string.
pub(crate) mod nonce_as_int {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &Nonce, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u32(value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Nonce, D::Error> {
    deserializer
      .deserialize_any(U32StrOrNumVisitor)
      .map(Nonce::new)
  }
}
