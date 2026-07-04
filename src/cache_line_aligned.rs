use std::ops::{Deref, DerefMut};
use std::convert::From;

// TODO: how to generalize this to all supported platforms?
#[repr(align(64))]
#[derive(PartialEq)]
pub struct CacheLineAligned<T> {
    value: T
}

impl<T> Deref for CacheLineAligned<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl<T> DerefMut for CacheLineAligned<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.value
    }
}

impl<T> From<T> for CacheLineAligned<T> {
    fn from(value: T) -> Self {
        Self { value }
    }
}

// SAFETY: `CacheLineAligned<T>` has only one member `T` and
// behaves transparently like `T` due to the `Deref` and `DerefMut`
// implementations.
unsafe impl<T> Sync for CacheLineAligned<T> where T: Sync {}

// SAFETY: `CacheLineAligned<T>` has only one member `T` and
// behaves transparently like `T` due to the `Deref` and `DerefMut`
// implementations.
unsafe impl<T> Send for CacheLineAligned<T> where T: Send {}
