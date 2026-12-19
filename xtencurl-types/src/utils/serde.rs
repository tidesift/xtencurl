use core::{fmt, marker::PhantomData};
use std::{string::String, vec::Vec};

use serde::{
  Deserialize, Deserializer, Serializer,
  de::{
    DeserializeOwned, Error, IntoDeserializer, MapAccess, SeqAccess, Visitor,
    value::{MapAccessDeserializer, MapDeserializer, SeqDeserializer, StringDeserializer},
  },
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

/// Serializes an [`AssetName`](crate::ids::AssetName) as a JSON string and deserializes from
/// either a JSON string (`"USD"`) or unsigned integer asset ID (`1`).
pub(crate) mod asset_name_or_id {
  use super::*;
  use crate::ids::AssetName;

  struct AssetNameOrIdVisitor;

  impl Visitor<'_> for AssetNameOrIdVisitor {
    type Value = AssetName;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("an asset symbol string or numeric asset id")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      Ok(AssetName::from(value))
    }

    fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
      Ok(AssetName::from(value))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      Ok(AssetName::from(std::format!("{value}")))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      if value < 0 {
        return Err(E::custom(format_args!("negative asset id `{value}`")));
      }
      Ok(AssetName::from(std::format!("{value}")))
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &AssetName,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.as_str())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<AssetName, D::Error> {
    deserializer.deserialize_any(AssetNameOrIdVisitor)
  }
}

/// Optional variant of [`asset_name_or_id`].
pub(crate) mod opt_asset_name_or_id {
  use super::*;
  use crate::ids::AssetName;

  struct AssetNameOrId(AssetName);

  impl<'de> Deserialize<'de> for AssetNameOrId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      asset_name_or_id::deserialize(deserializer).map(Self)
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<AssetName>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&value.as_ref().map(AssetName::as_str), serializer)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<AssetName>, D::Error> {
    Option::<AssetNameOrId>::deserialize(deserializer).map(|opt| opt.map(|v| v.0))
  }
}

/// Serializes a [`Utf8Bytes`](packvec::Utf8Bytes) identifier as a JSON string and deserializes
/// from either a JSON string (`"wd-1"`) or an integer (`42`).
pub(crate) mod utf8_str_or_int {
  use packvec::Utf8Bytes;

  use super::*;

  struct Utf8StrOrIntVisitor;

  impl Visitor<'_> for Utf8StrOrIntVisitor {
    type Value = Utf8Bytes;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a string or integer identifier")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      Ok(Utf8Bytes::copy_from_str(value))
    }

    fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
      Ok(crate::utf8_from_string(value))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      Ok(crate::utf8_from_string(std::format!("{value}")))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      Ok(crate::utf8_from_string(std::format!("{value}")))
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Utf8Bytes,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.as_str())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Utf8Bytes, D::Error> {
    deserializer.deserialize_any(Utf8StrOrIntVisitor)
  }
}

/// Owned value buffer used only when a JSON object places a discriminator-dependent payload
/// (`data`, `selector`, `params`) before its tag (`type`, `scope`, `method`).
///
/// Preserves exact entry order and duplicate map keys via `Vec<(Self, Self)>` so inner
/// `Deserialize` implementations enforce `strict-serde` duplicate/unknown-field rules identically
/// to the zero-allocation streaming fast path.
pub(crate) enum BufferedValue {
  Null,
  Bool(bool),
  I64(i64),
  U64(u64),
  I128(i128),
  U128(u128),
  F64(f64),
  Char(char),
  Str(String),
  Bytes(Vec<u8>),
  Seq(Vec<Self>),
  Map(Vec<(Self, Self)>),
}

impl BufferedValue {
  #[inline]
  pub(crate) fn deserialize_into<T, E>(self) -> Result<T, E>
  where
    T: DeserializeOwned,
    E: Error,
  {
    T::deserialize(BufferedDeserializer::<E>::new(self))
  }
}

impl<'de> Deserialize<'de> for BufferedValue {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct BufferedValueVisitor;

    impl<'de> Visitor<'de> for BufferedValueVisitor {
      type Value = BufferedValue;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any valid value")
      }

      fn visit_bool<E: Error>(self, v: bool) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bool(v))
      }

      fn visit_i64<E: Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(BufferedValue::I64(v))
      }

      fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(BufferedValue::U64(v))
      }

      fn visit_i128<E: Error>(self, v: i128) -> Result<Self::Value, E> {
        Ok(BufferedValue::I128(v))
      }

      fn visit_u128<E: Error>(self, v: u128) -> Result<Self::Value, E> {
        Ok(BufferedValue::U128(v))
      }

      fn visit_f64<E: Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok(BufferedValue::F64(v))
      }

      fn visit_char<E: Error>(self, v: char) -> Result<Self::Value, E> {
        Ok(BufferedValue::Char(v))
      }

      fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(String::from(v)))
      }

      fn visit_string<E: Error>(self, v: String) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(v))
      }

      fn visit_bytes<E: Error>(self, v: &[u8]) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(Vec::from(v)))
      }

      fn visit_byte_buf<E: Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(v))
      }

      fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
      ) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1024));
        while let Some(elem) = seq.next_element()? {
          items.push(elem);
        }
        Ok(BufferedValue::Seq(items))
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0).min(1024));
        while let Some(entry) = map.next_entry()? {
          entries.push(entry);
        }
        Ok(BufferedValue::Map(entries))
      }
    }

    deserializer.deserialize_any(BufferedValueVisitor)
  }
}

pub(crate) struct BufferedDeserializer<E> {
  value: BufferedValue,
  _error: PhantomData<fn() -> E>,
}

impl<E> BufferedDeserializer<E> {
  #[inline]
  fn new(value: BufferedValue) -> Self {
    Self {
      value,
      _error: PhantomData,
    }
  }
}

impl<E: Error> IntoDeserializer<'_, E> for BufferedValue {
  type Deserializer = BufferedDeserializer<E>;

  #[inline]
  fn into_deserializer(self) -> Self::Deserializer {
    BufferedDeserializer::new(self)
  }
}

impl<'de, E: Error> Deserializer<'de> for BufferedDeserializer<E> {
  type Error = E;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_unit(),
      BufferedValue::Bool(v) => visitor.visit_bool(v),
      BufferedValue::I64(v) => visitor.visit_i64(v),
      BufferedValue::U64(v) => visitor.visit_u64(v),
      BufferedValue::I128(v) => visitor.visit_i128(v),
      BufferedValue::U128(v) => visitor.visit_u128(v),
      BufferedValue::F64(v) => visitor.visit_f64(v),
      BufferedValue::Char(v) => visitor.visit_char(v),
      BufferedValue::Str(v) => visitor.visit_string(v),
      BufferedValue::Bytes(v) => visitor.visit_byte_buf(v),
      BufferedValue::Seq(items) => visitor.visit_seq(SeqDeserializer::new(items.into_iter())),
      BufferedValue::Map(entries) => visitor.visit_map(MapDeserializer::new(entries.into_iter())),
    }
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_none(),
      other => visitor.visit_some(Self::new(other)),
    }
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Str(s) => visitor.visit_enum(StringDeserializer::new(s)),
      BufferedValue::Map(entries) => visitor.visit_enum(MapAccessDeserializer::new(
        MapDeserializer::new(entries.into_iter()),
      )),
      other => Self::new(other).deserialize_any(visitor),
    }
  }

  fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    drop(self.value);
    visitor.visit_unit()
  }

  serde::forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
    bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier
  }
}
