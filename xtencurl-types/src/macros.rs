macro_rules! closed_str_enum_impls {
  ($name:ident, $err:ty) => {
    impl TryFrom<&str> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: &str) -> Result<Self, Self::Error> {
        Self::from_str_inner(s)
      }
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
    impl TryFrom<smol_str::SmolStr> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: smol_str::SmolStr) -> Result<Self, Self::Error> {
        Self::from_str_inner(s.as_str())
      }
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
    impl TryFrom<std::string::String> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: std::string::String) -> Result<Self, Self::Error> {
        Self::from_str_inner(s.as_str())
      }
    }

    impl core::str::FromStr for $name {
      type Err = $err;

      #[inline]
      fn from_str(s: &str) -> Result<Self, Self::Err> {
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
    pub struct $name(smol_str::SmolStr);

    impl $name {
      /// Creates a value from its underlying `SmolStr`.
      #[inline]
      pub const fn new(value: smol_str::SmolStr) -> Self {
        Self(value)
      }

      /// Returns the underlying string slice.
      #[inline]
      pub fn as_str(&self) -> &str {
        self.0.as_str()
      }

      /// Consumes `self` and returns the inner `SmolStr`.
      #[inline]
      pub fn into_inner(self) -> smol_str::SmolStr {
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

    impl From<smol_str::SmolStr> for $name {
      #[inline]
      fn from(value: smol_str::SmolStr) -> Self {
        Self(value)
      }
    }

    impl From<$name> for smol_str::SmolStr {
      #[inline]
      fn from(value: $name) -> Self {
        value.0
      }
    }

    impl From<&str> for $name {
      #[inline]
      fn from(s: &str) -> Self {
        Self(smol_str::SmolStr::new(s))
      }
    }

    impl From<std::string::String> for $name {
      #[inline]
      fn from(s: std::string::String) -> Self {
        Self(smol_str::SmolStr::from(s))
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
        self.0 == other
      }
    }

    impl PartialEq<&str> for $name {
      #[inline]
      fn eq(&self, other: &&str) -> bool {
        self.0 == *other
      }
    }

    impl PartialEq<$name> for str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.0 == self
      }
    }

    impl PartialEq<$name> for &str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.0 == *self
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
        Self::from_str_inner(s)
      }
    }

    impl From<smol_str::SmolStr> for $name {
      #[inline]
      fn from(s: smol_str::SmolStr) -> Self {
        Self::from_str_inner(s)
      }
    }

    impl From<std::string::String> for $name {
      #[inline]
      fn from(s: std::string::String) -> Self {
        Self::from_str_inner(s)
      }
    }

    impl core::str::FromStr for $name {
      type Err = core::convert::Infallible;

      #[inline]
      fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::from_str_inner(s))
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
              let parsed = $name::from_str_inner(value);
              #[cfg(feature = "strict-serde")]
              if parsed.is_other() {
                return Err(Error::custom(format_args!(
                  "unknown variant `{value}` for {}",
                  $expecting
                )));
              }
              Ok(parsed)
            }

            fn visit_string<E>(self, value: std::string::String) -> Result<Self::Value, E>
            where
              E: Error,
            {
              let parsed = $name::from_str_inner(value);
              #[cfg(feature = "strict-serde")]
              if parsed.is_other() {
                return Err(Error::custom(format_args!(
                  "unknown variant `{parsed}` for {}",
                  $expecting
                )));
              }
              Ok(parsed)
            }
          }

          deserializer.deserialize_string(EnumVisitor)
        }
      }
    };
  };
}
