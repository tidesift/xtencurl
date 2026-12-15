macro_rules! closed_str_enum_impls {
  ($name:ident, $err:ty) => {
    impl TryFrom<&str> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: &str) -> Result<Self, $err> {
        Self::from_str_inner(s)
      }
    }

    impl TryFrom<packvec::Utf8Bytes> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: packvec::Utf8Bytes) -> Result<Self, $err> {
        Self::from_str_inner(s.as_str())
      }
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
    impl TryFrom<std::string::String> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: std::string::String) -> Result<Self, $err> {
        Self::from_str_inner(s.as_str())
      }
    }

    impl core::str::FromStr for $name {
      type Err = $err;

      #[inline]
      fn from_str(s: &str) -> Result<Self, $err> {
        Self::from_str_inner(s)
      }
    }

    impl AsRef<str> for $name {
      #[inline]
      fn as_ref(&self) -> &str {
        self.as_str()
      }
    }

    impl PartialEq<str> for $name {
      #[inline]
      fn eq(&self, other: &str) -> bool {
        self.as_str() == other
      }
    }

    impl PartialEq<&str> for $name {
      #[inline]
      fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
      }
    }

    impl PartialEq<$name> for str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == self
      }
    }

    impl PartialEq<$name> for &str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == *self
      }
    }
  };
}

macro_rules! int_id_newtype {
  (
    $(#[$meta:meta])*
    $name:ident($inner:ty)
  ) => {
    $(#[$meta])*
    #[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, vitrina::View)]
    #[view(view = copy, skip)]
    #[repr(transparent)]
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[cfg_attr(feature = "serde", serde(transparent))]
    pub struct $name($inner);

    impl $name {
      /// Creates a new value from its raw integer representation.
      #[inline]
      pub const fn new(value: $inner) -> Self {
        Self(value)
      }

      /// Returns the underlying integer representation.
      #[inline]
      pub const fn get(self) -> $inner {
        self.0
      }
    }

    impl From<$inner> for $name {
      #[inline]
      fn from(value: $inner) -> Self {
        Self(value)
      }
    }

    impl From<$name> for $inner {
      #[inline]
      fn from(value: $name) -> Self {
        value.0
      }
    }

    impl core::fmt::Display for $name {
      #[inline]
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.0, f)
      }
    }

    impl core::str::FromStr for $name {
      type Err = core::num::ParseIntError;

      #[inline]
      fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<$inner>().map(Self)
      }
    }
  };
}

#[cfg(any(feature = "std", feature = "alloc"))]
macro_rules! string_id_newtype {
  (
    $(#[$meta:meta])*
    $name:ident
  ) => {
    $(#[$meta])*
    #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, vitrina::View)]
    #[view(skip)]
    #[repr(transparent)]
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[cfg_attr(feature = "serde", serde(transparent))]
    pub struct $name(packvec::Utf8Bytes);

    impl $name {
      /// Creates a value from its underlying [`Utf8Bytes`](crate::Utf8Bytes).
      #[inline]
      pub const fn new(value: packvec::Utf8Bytes) -> Self {
        Self(value)
      }

      /// Creates a value by borrowing a static string slice without copying or allocating.
      #[inline]
      pub const fn from_static(s: &'static str) -> Self {
        Self(packvec::Utf8Bytes::from_static(s))
      }

      /// Returns the underlying string slice.
      #[inline]
      pub fn as_str(&self) -> &str {
        self.0.as_str()
      }

      /// Consumes `self` and returns the inner [`Utf8Bytes`](crate::Utf8Bytes).
      #[inline]
      pub fn into_inner(self) -> packvec::Utf8Bytes {
        self.0
      }
    }

    impl core::ops::Deref for $name {
      type Target = str;

      #[inline]
      fn deref(&self) -> &Self::Target {
        self.0.as_str()
      }
    }

    impl AsRef<str> for $name {
      #[inline]
      fn as_ref(&self) -> &str {
        self.0.as_str()
      }
    }

    impl core::borrow::Borrow<str> for $name {
      #[inline]
      fn borrow(&self) -> &str {
        self.0.as_str()
      }
    }

    impl core::fmt::Display for $name {
      #[inline]
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.0.as_str())
      }
    }

    impl From<packvec::Utf8Bytes> for $name {
      #[inline]
      fn from(value: packvec::Utf8Bytes) -> Self {
        Self(value)
      }
    }

    impl From<$name> for packvec::Utf8Bytes {
      #[inline]
      fn from(value: $name) -> Self {
        value.0
      }
    }

    impl From<&str> for $name {
      #[inline]
      fn from(s: &str) -> Self {
        Self(packvec::Utf8Bytes::copy_from_str(s))
      }
    }

    impl From<std::string::String> for $name {
      #[inline]
      fn from(s: std::string::String) -> Self {
        Self(crate::utf8_from_string(s))
      }
    }

    impl core::str::FromStr for $name {
      type Err = core::convert::Infallible;

      #[inline]
      fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::from(s))
      }
    }

    impl PartialEq<str> for $name {
      #[inline]
      fn eq(&self, other: &str) -> bool {
        self.as_str() == other
      }
    }

    impl PartialEq<&str> for $name {
      #[inline]
      fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
      }
    }

    impl PartialEq<$name> for str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == self
      }
    }

    impl PartialEq<$name> for &str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == *self
      }
    }
  };
}

#[cfg(any(feature = "std", feature = "alloc"))]
macro_rules! open_str_enum_impls {
  ($name:ident, $expecting:literal) => {
    impl core::fmt::Display for $name {
      #[inline]
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
      }
    }

    impl AsRef<str> for $name {
      #[inline]
      fn as_ref(&self) -> &str {
        self.as_str()
      }
    }

    impl From<&str> for $name {
      #[inline]
      fn from(s: &str) -> Self {
        Self::from_known_str(s).unwrap_or_else(|| Self::Other(packvec::Utf8Bytes::copy_from_str(s)))
      }
    }

    impl From<packvec::Utf8Bytes> for $name {
      #[inline]
      fn from(s: packvec::Utf8Bytes) -> Self {
        if let Some(known) = Self::from_known_str(s.as_str()) {
          known
        } else {
          Self::Other(s)
        }
      }
    }

    impl From<std::string::String> for $name {
      #[inline]
      fn from(s: std::string::String) -> Self {
        if let Some(known) = Self::from_known_str(s.as_str()) {
          known
        } else {
          Self::Other(crate::utf8_from_string(s))
        }
      }
    }

    impl core::str::FromStr for $name {
      type Err = core::convert::Infallible;

      #[inline]
      fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::from(s))
      }
    }

    impl PartialEq<str> for $name {
      #[inline]
      fn eq(&self, other: &str) -> bool {
        self.as_str() == other
      }
    }

    impl PartialEq<&str> for $name {
      #[inline]
      fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
      }
    }

    impl PartialEq<$name> for str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == self
      }
    }

    impl PartialEq<$name> for &str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == *self
      }
    }

    #[cfg(feature = "serde")]
    const _: () = {
      use serde::{
        Deserialize, Deserializer, Serialize, Serializer,
        de::{Error, Visitor},
      };

      impl Serialize for $name {
        #[inline]
        fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        where
          S: Serializer,
        {
          serializer.serialize_str(self.as_str())
        }
      }

      impl<'de> Deserialize<'de> for $name {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
          D: Deserializer<'de>,
        {
          struct EnumVisitor;

          impl Visitor<'_> for EnumVisitor {
            type Value = $name;

            fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
              formatter.write_str($expecting)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
              E: Error,
            {
              #[cfg(feature = "strict-serde")]
              {
                $name::from_known_str(value).ok_or_else(|| {
                  Error::custom(format_args!("unknown variant `{value}` for {}", $expecting))
                })
              }
              #[cfg(not(feature = "strict-serde"))]
              {
                Ok($name::from(value))
              }
            }

            fn visit_string<E>(self, value: std::string::String) -> Result<Self::Value, E>
            where
              E: Error,
            {
              #[cfg(feature = "strict-serde")]
              {
                $name::from_known_str(value.as_str()).ok_or_else(|| {
                  Error::custom(format_args!("unknown variant `{value}` for {}", $expecting))
                })
              }
              #[cfg(not(feature = "strict-serde"))]
              {
                Ok($name::from(value))
              }
            }
          }

          deserializer.deserialize_string(EnumVisitor)
        }
      }
    };
  };
}
