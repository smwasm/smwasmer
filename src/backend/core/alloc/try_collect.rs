use crate::wasmtime_core::alloc::TryVec;
use crate::wasmtime_core::error::OutOfMemory;
use ::alloc::boxed::Box;

/// Extension trait for an `Iterator` to fallibly collect into a container.
pub trait TryCollect: Iterator {
    /// Attempts to collect the iterator `self` into `B`.
    ///
    /// Same as [`Iterator::collect`] except returns OOM instead of aborting.
    fn try_collect<B, E>(self) -> Result<B, E>
    where
        B: TryFromIterator<Self::Item, E>,
        Self: Sized,
    {
        B::try_from_iter(self)
    }
}

impl<I: Iterator> TryCollect for I {}

/// Analogue of [`FromIterator`] in the standard library, but used with
/// [`TryCollect::try_collect`] instead.
pub trait TryFromIterator<T, E>: Sized {
    /// Creates an instance of this collection from the `iter` provided.
    ///
    /// Does not abort on OOM but instead returns an error.
    fn try_from_iter<I>(iter: I) -> Result<Self, E>
    where
        I: Iterator<Item = T>;
}

impl<T> TryFromIterator<T, OutOfMemory> for TryVec<T> {
    fn try_from_iter<I>(iter: I) -> Result<Self, OutOfMemory>
    where
        I: Iterator<Item = T>,
    {
        let mut result = TryVec::with_capacity(iter.size_hint().0)?;
        for item in iter {
            result.push(item)?;
        }
        Ok(result)
    }
}

impl<T> TryFromIterator<T, OutOfMemory> for Box<[T]> {
    fn try_from_iter<I>(iter: I) -> Result<Self, OutOfMemory>
    where
        I: Iterator<Item = T>,
    {
        let vec = TryVec::try_from_iter(iter)?;
        vec.into_boxed_slice()
    }
}

impl<T, E> TryFromIterator<Result<T, E>, E> for TryVec<T>
where
    E: From<OutOfMemory>,
{
    fn try_from_iter<I>(iter: I) -> Result<Self, E>
    where
        I: Iterator<Item = Result<T, E>>,
    {
        let mut result = TryVec::with_capacity(iter.size_hint().0)?;
        for item in iter {
            result.push(item?)?;
        }
        Ok(result)
    }
}

impl<T, E> TryFromIterator<Result<T, E>, E> for Box<[T]>
where
    E: From<OutOfMemory>,
{
    fn try_from_iter<I>(iter: I) -> Result<Self, E>
    where
        I: Iterator<Item = Result<T, E>>,
    {
        let vec = iter.try_collect::<TryVec<_>, E>()?;
        Ok(vec.into_boxed_slice()?)
    }
}

/// Analogue of [`Extend`] except handles OOM conditions.
pub trait TryExtend<T> {
    /// Extends `self` with the items from `iter`.
    ///
    /// Returns an error if allocation fails while adding items to `self`. If an
    /// OOM happens then some items from `iter` may have been added to `self`
    /// already. On OOM no further items from the iterator will be consumed.
    fn try_extend<I>(&mut self, iter: I) -> Result<(), OutOfMemory>
    where
        I: IntoIterator<Item = T>;
}

impl<T> TryExtend<T> for TryVec<T> {
    fn try_extend<I>(&mut self, iter: I) -> Result<(), OutOfMemory>
    where
        I: IntoIterator<Item = T>,
    {
        let iter = iter.into_iter();
        self.reserve(iter.size_hint().0)?;
        for item in iter {
            self.push(item)?;
        }
        Ok(())
    }
}

