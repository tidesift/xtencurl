use core::{
  borrow::Borrow,
  cmp::Ordering,
  fmt,
  hash::{Hash, Hasher},
  ops::{Deref, Index},
  slice,
};

use packvec::ThinVec;

/// Compact, reference-counted immutable slice backed by [`packvec::ThinVec`].
///
/// Wraps [`packvec::ThinVec`] transparently so `xtencurl-types` exposes single-word
/// reference-counted response slices with `O(1)` cloning, null-pointer niche optimization, and
/// [`vitrina::Viewable`] slice projection (`&[T]`) on struct accessors.
#[repr(transparent)]
pub struct PackVec<T>(ThinVec<T>);

impl<T> PackVec<T> {
  /// Creates an empty `PackVec` without allocating.
  #[inline]
  pub const fn empty() -> Self {
    Self(ThinVec::empty())
  }

  /// Creates an empty `PackVec` without allocating, identical to [`Self::empty`].
  #[inline]
  pub const fn new() -> Self {
    Self::empty()
  }

  /// Returns `true` if the slice contains no elements.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }

  /// Returns the underlying slice.
  #[inline]
  pub fn as_slice(&self) -> &[T] {
    self.0.as_slice()
  }

  /// Returns the number of elements in the slice.
  #[inline]
  pub fn len(&self) -> usize {
    self.0.len()
  }

  /// Returns an iterator over the elements of the slice.
  #[inline]
  pub fn iter(&self) -> slice::Iter<'_, T> {
    self.0.iter()
  }

  /// Replaces `self` with an empty handle without allocating and returns the previous value.
  #[inline]
  #[must_use]
  pub fn take(&mut self) -> Self {
    Self(self.0.take())
  }

  /// Returns the number of strong references to the backing allocation, or `0` if empty.
  #[inline]
  pub fn strong_count(&self) -> usize {
    self.0.strong_count()
  }

  /// Returns `true` if two `PackVec` handles point to the same allocation (or are both empty).
  #[inline]
  pub fn ptr_eq(this: &Self, other: &Self) -> bool {
    ThinVec::ptr_eq(&this.0, &other.0)
  }

  /// Consumes `self` and returns the inner [`ThinVec`].
  #[inline]
  pub fn into_inner(self) -> ThinVec<T> {
    self.0
  }
}

#[cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr")))
)]
impl<T> PackVec<T> {
  /// Creates a `PackVec` by cloning the elements of `values`.
  #[inline]
  pub fn from_slice(values: &[T]) -> Self
  where
    T: Clone,
  {
    Self(ThinVec::from_slice(values))
  }

  /// Creates a `PackVec` from an exact-size iterator.
  #[inline]
  pub fn from_exact_iter<I>(iter: I) -> Self
  where
    I: IntoIterator<Item = T>,
    I::IntoIter: ExactSizeIterator,
  {
    Self(ThinVec::from_exact_iter(iter))
  }

  /// Creates a `PackVec` by cloning the elements of `values`, returning an error on overflow or
  /// allocation failure.
  #[inline]
  pub fn try_from_slice(values: &[T]) -> Result<Self, packvec::TryReserveError>
  where
    T: Clone,
  {
    ThinVec::try_from_slice(values).map(Self)
  }

  /// Creates a `PackVec` from an iterator without aborting on allocation failure or overflow.
  #[inline]
  pub fn try_from_iter<I: IntoIterator<Item = T>>(
    iter: I,
  ) -> Result<Self, packvec::TryReserveError> {
    ThinVec::try_from_iter(iter).map(Self)
  }

  /// Moves the elements of a `Vec<T>` into a tightly packed `PackVec<T>`.
  #[inline]
  pub fn try_from_vec(values: std::vec::Vec<T>) -> Result<Self, std::vec::Vec<T>> {
    ThinVec::try_from_vec(values).map(Self)
  }
}

impl<T> Default for PackVec<T> {
  #[inline]
  fn default() -> Self {
    Self::empty()
  }
}

impl<T> Clone for PackVec<T> {
  #[inline]
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Deref for PackVec<T> {
  type Target = [T];

  #[inline]
  fn deref(&self) -> &[T] {
    self.as_slice()
  }
}

impl<T> AsRef<[T]> for PackVec<T> {
  #[inline]
  fn as_ref(&self) -> &[T] {
    self.as_slice()
  }
}

impl<T> Borrow<[T]> for PackVec<T> {
  #[inline]
  fn borrow(&self) -> &[T] {
    self.as_slice()
  }
}

impl<T, I> Index<I> for PackVec<T>
where
  [T]: Index<I>,
{
  type Output = <[T] as Index<I>>::Output;

  #[inline]
  #[track_caller]
  fn index(&self, index: I) -> &Self::Output {
    &self.as_slice()[index]
  }
}

impl<'a, T> IntoIterator for &'a PackVec<T> {
  type Item = &'a T;
  type IntoIter = slice::Iter<'a, T>;

  #[inline]
  fn into_iter(self) -> Self::IntoIter {
    self.iter()
  }
}

impl<T: fmt::Debug> fmt::Debug for PackVec<T> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Debug::fmt(self.as_slice(), f)
  }
}

impl<T: PartialEq> PartialEq for PackVec<T> {
  #[inline]
  fn eq(&self, other: &Self) -> bool {
    self.as_slice() == other.as_slice()
  }
}

impl<T: Eq> Eq for PackVec<T> {}

impl<T: PartialOrd> PartialOrd for PackVec<T> {
  #[inline]
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    self.as_slice().partial_cmp(other.as_slice())
  }
}

impl<T: Ord> Ord for PackVec<T> {
  #[inline]
  fn cmp(&self, other: &Self) -> Ordering {
    self.as_slice().cmp(other.as_slice())
  }
}

impl<T: Hash> Hash for PackVec<T> {
  #[inline]
  fn hash<H: Hasher>(&self, state: &mut H) {
    self.as_slice().hash(state);
  }
}

impl<T: PartialEq> PartialEq<[T]> for PackVec<T> {
  #[inline]
  fn eq(&self, other: &[T]) -> bool {
    self.as_slice() == other
  }
}

impl<T: PartialEq> PartialEq<&[T]> for PackVec<T> {
  #[inline]
  fn eq(&self, other: &&[T]) -> bool {
    self.as_slice() == *other
  }
}

impl<T: PartialEq, const N: usize> PartialEq<[T; N]> for PackVec<T> {
  #[inline]
  fn eq(&self, other: &[T; N]) -> bool {
    self.as_slice() == other.as_slice()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl<T: PartialEq> PartialEq<std::vec::Vec<T>> for PackVec<T> {
  #[inline]
  fn eq(&self, other: &std::vec::Vec<T>) -> bool {
    self.as_slice() == other.as_slice()
  }
}

impl<T> From<ThinVec<T>> for PackVec<T> {
  #[inline]
  fn from(thin: ThinVec<T>) -> Self {
    Self(thin)
  }
}

impl<T> From<PackVec<T>> for ThinVec<T> {
  #[inline]
  fn from(vec: PackVec<T>) -> Self {
    vec.0
  }
}

#[cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr")))
)]
impl<T> From<std::vec::Vec<T>> for PackVec<T> {
  #[inline]
  fn from(values: std::vec::Vec<T>) -> Self {
    Self(ThinVec::from(values))
  }
}

#[cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr")))
)]
impl<T> From<std::boxed::Box<[T]>> for PackVec<T> {
  #[inline]
  fn from(values: std::boxed::Box<[T]>) -> Self {
    Self(ThinVec::from(values))
  }
}

#[cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr")))
)]
impl<T: Clone> From<&[T]> for PackVec<T> {
  #[inline]
  fn from(values: &[T]) -> Self {
    Self::from_slice(values)
  }
}

#[cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr")))
)]
impl<T, const N: usize> From<[T; N]> for PackVec<T> {
  #[inline]
  fn from(array: [T; N]) -> Self {
    Self(ThinVec::from(array))
  }
}

#[cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(any(feature = "std", feature = "alloc"), target_has_atomic = "ptr")))
)]
impl<T> FromIterator<T> for PackVec<T> {
  #[inline]
  fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
    Self(ThinVec::from_iter(iter))
  }
}

vitrina::viewable! {
  const_mut impl [T] PackVec<T> {
    view<'a>(slice) -> &'a [T] { slice.as_slice() }
    view_ref<'a>(slice) -> &'a PackVec<T> { slice }
    view_mut<'a>(slice) -> &'a mut PackVec<T> { slice }
    view_ref_mut<'a>(slice) -> &'a mut PackVec<T> { slice }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  impl<T: Serialize> Serialize for PackVec<T> {
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
      S: Serializer,
    {
      self.0.serialize(serializer)
    }
  }

  impl<'de, T: Deserialize<'de>> Deserialize<'de> for PackVec<T> {
    #[inline]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
      D: Deserializer<'de>,
    {
      ThinVec::<T>::deserialize(deserializer).map(Self)
    }
  }
};
