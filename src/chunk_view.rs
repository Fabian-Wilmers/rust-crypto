use std::{
    borrow::Cow,
    marker::PhantomData,
};

///
/// THIS FILE WAS GENERATED USING AI
/// After trying my own versions of this multiple times, lifetimes proved a bit too hard to handle in the beginning,
/// So I chose gen AI that I could audit and learn from easily over importing an existing crate for a zerocopy implementation.
/// 


/// Integer types supported by ChunkView.
///
/// Values are always interpreted as little-endian, regardless of
/// the native endianness of the machine.
pub trait LeInt: Copy + 'static {
    const SIZE: usize;

    fn from_le_bytes(bytes: &[u8]) -> Self;
}

macro_rules! impl_le_int {
    ($ty:ty, $size:expr) => {
        impl LeInt for $ty {
            const SIZE: usize = $size;

            #[inline]
            fn from_le_bytes(bytes: &[u8]) -> Self {
                debug_assert_eq!(bytes.len(), Self::SIZE);

                let bytes: [u8; $size] =
                    bytes.try_into().expect("incorrect integer byte length");

                <$ty>::from_le_bytes(bytes)
            }
        }
    };
}

impl_le_int!(u8, 1);
impl_le_int!(u16, 2);
impl_le_int!(u32, 4);
impl_le_int!(u64, 8);
impl_le_int!(u128, 16);


/// A zero-copy view over an arbitrary byte buffer.
///
/// `N` is expressed in number of `T` values, not bytes.
///
/// For example:
///     
/// "ChunkView::<u32, 16>::new(data)""
///
/// represents chunks of 16 u32s = 64 bytes.
///
/// The underlying bytes are never copied by ChunkView itself.
#[derive(Clone, Copy)]
pub struct ChunkView<'a, T: LeInt, const N: usize> {
    buf: &'a [u8],
    _marker: PhantomData<[T; N]>,
}

impl<'a, T: LeInt, const N: usize> ChunkView<'a, T, N> {
    pub fn new(buf: &'a [u8]) -> Self {
        assert!(N > 0, "N must be greater than zero");

        let chunk_bytes = N
            .checked_mul(T::SIZE)
            .expect("chunk size overflow");

        assert!(
            chunk_bytes > 0,
            "chunk size must be greater than zero"
        );

        Self {
            buf,
            _marker: PhantomData,
        }
    }

    /// Takes the same buffer as the current view and returns a new view on the same data,
    /// using a different data geometry
    /// i.e. let view = ChunkView::<u32, 8>.new(data);
    /// becomes
    /// view.reinterpret::<u64, 16>();
    pub fn reinterpret<U: LeInt, const M: usize>(&self) -> ChunkView<'a, U, M> {
        ChunkView::<U, M>::new(self.buf)
    }

    /// Number of complete chunks in the input.
    ///
    /// The final incomplete chunk, if any, is not counted.
    pub fn complete_len(&self) -> usize {
        self.buf.len() / self.chunk_bytes()
    }

    /// Whether the input contains no bytes.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Number of bytes in one chunk.
    pub fn chunk_bytes(&self) -> usize {
        N * T::SIZE
    }

    /// Number of T values in each chunk.
    pub fn chunk_len(&self) -> usize {
        N
    }

    /// Total input length in bytes.
    pub fn byte_len(&self) -> usize {
        self.buf.len()
    }

    /// Number of bytes in the incomplete tail.
    pub fn remainder_len(&self) -> usize {
        self.buf.len() % self.chunk_bytes()
    }

    /// Number of bytes required to pad the input to a complete chunk.
    ///
    /// Returns zero if the input is already evenly divisible.
    pub fn padding_len(&self) -> usize {
        let remainder = self.remainder_len();

        if remainder == 0 {
            0
        } else {
            self.chunk_bytes() - remainder
        }
    }

    /// Get a complete chunk by index.
    ///
    /// Returns None for the incomplete tail.
    pub fn get(&self, index: usize) -> Option<Chunk<'a, T>> {
        let chunk_bytes = self.chunk_bytes();

        let start = index.checked_mul(chunk_bytes)?;
        let end = start.checked_add(chunk_bytes)?;

        if end > self.buf.len() {
            return None;
        }

        Some(Chunk::borrowed(&self.buf[start..end]))
    }

    /// Iterate over complete chunks.
    ///
    /// Panics if the input length is not exactly divisible by
    /// the chunk size.
    pub fn exact(&self) -> ExactChunks<'_, 'a, T, N> {
        assert_eq!(
            self.remainder_len(),
            0,
            "input length {} is not divisible by chunk size {}",
            self.buf.len(),
            self.chunk_bytes()
        );

        ExactChunks {
            view: self,
            index: 0,
        }
    }

    /// Iterate over chunks, zero-padding the final incomplete chunk.
    ///
    /// All complete chunks are zero-copy.
    ///
    /// If there is an incomplete final chunk, only the missing bytes
    /// are allocated. The original bytes in that chunk remain borrowed.
    pub fn zero_pad(&self) -> PaddedChunks<'_, 'a, T, N> {
        PaddedChunks {
            view: self,
            index: 0,
        }
    }

    /// Same as `zero_pad`, but also returns the number of padding bytes
    /// associated with each chunk.
    ///
    /// Complete chunks have a padding length of zero.
    pub fn zero_pad_with_len(&self) -> PaddedChunksWithLen<'_, 'a, T, N> {
        PaddedChunksWithLen {
            inner: self.zero_pad(),
        }
    }

    /// Returns Iterator over chunks but the last chunk might not have N.
    /// Treat each chunk more like a vector than a [T;N].
    /// 
    /// Will fail if there are not enogh bytes to evenly go into T. 
    /// No padding is added.
    pub fn unexact(&self) -> UnexactChunks<'_, 'a, T, N> {
        assert_eq!(
            self.buf.len() % T::SIZE,
            0,
            "input length {} is not divisible by T size {}",
            self.buf.len(),
            T::SIZE
        );

        UnexactChunks {
            view: self,
            index: 0,
        }
    }

    /// Return Iterator over chunks of T;N but padded with the ammounts of padding used
    /// i.e. if 10 bytes needed to be padded, it would pad 10 bytes containing the value "10"
    /// It always pads at least one byte, so the last byte is always the padding
    pub fn pkcs(&self) -> PkcsChunks<'_, 'a, T, N> {
        assert!(
            self.chunk_bytes() <= u8::MAX as usize,
            "PKCS#7 requires chunk size <= 255 bytes"
        );

        PkcsChunks {
            view: self,
            index: 0,
        }
    }
}


/// A chunk of little-endian integer data.
///
/// `Borrowed` means the chunk points directly into the original input.
///
/// `Owned` only occurs for a padded final chunk. In that case the
/// allocation contains the original tail followed by zero bytes.
///
/// The actual integer values are decoded on demand, so even an owned
/// padded chunk does not require a second conversion allocation.
pub struct Chunk<'a, T: LeInt> {
    bytes: Cow<'a, [u8]>,
    _marker: PhantomData<T>,
}

impl<'a, T: LeInt> Chunk<'a, T> {
    fn borrowed(bytes: &'a [u8]) -> Self {
        Self {
            bytes: Cow::Borrowed(bytes),
            _marker: PhantomData,
        }
    }

    fn owned(bytes: Vec<u8>) -> Self {
        Self {
            bytes: Cow::Owned(bytes),
            _marker: PhantomData,
        }
    }

    /// Number of T values in this chunk.
    pub fn len(&self) -> usize {
        self.bytes.len() / T::SIZE
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Number of bytes in this chunk.
    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    /// Read one integer from the chunk.
    ///
    /// This performs a little-endian conversion but does not allocate.
    pub fn get(&self, index: usize) -> Option<T> {
        let start = index.checked_mul(T::SIZE)?;
        let end = start.checked_add(T::SIZE)?;

        if end > self.bytes.len() {
            return None;
        }

        Some(T::from_le_bytes(&self.bytes[start..end]))
    }

    /// Iterate over the integer values in this chunk.
    pub fn iter(&self) -> ChunkIter<'_, T> {
        ChunkIter {
            bytes: &self.bytes,
            index: 0,
            _marker: PhantomData,
        }
    }

    /// Access the underlying bytes.
    ///
    /// This is always zero-copy.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    
    pub fn to_array<const N: usize>(&self) -> Option<[T; N]> {
        if self.len() != N {
            return None;
        }

        Some(std::array::from_fn(|i| self.get(i).unwrap()))
    }


    /// Returns true if this chunk is backed directly by the original
    /// input buffer.
    pub fn is_borrowed(&self) -> bool {
        matches!(self.bytes, Cow::Borrowed(_))
    }

    /// Returns true if this chunk owns an allocated buffer.
    pub fn is_owned(&self) -> bool {
        matches!(self.bytes, Cow::Owned(_))
    }
}

impl<'a, T: LeInt> IntoIterator for &'a Chunk<'a, T> {
    type Item = T;
    type IntoIter = ChunkIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T: LeInt, const N: usize> TryFrom<Chunk<'a, T>> for [T; N] {
    type Error = &'static str;

    fn try_from(chunk: Chunk<'a, T>) -> Result<Self, Self::Error> {
        if chunk.len() != N {
            return Err("chunk length does not match array length");
        }

        chunk
            .iter()
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "failed to construct array")
    }
}



/// Iterator over the values inside one Chunk.
pub struct ChunkIter<'a, T: LeInt> {
    bytes: &'a [u8],
    index: usize,
    _marker: PhantomData<T>,
}

impl<'a, T: LeInt> Iterator for ChunkIter<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.index.checked_mul(T::SIZE)?;
        let end = start.checked_add(T::SIZE)?;

        if end > self.bytes.len() {
            return None;
        }

        self.index += 1;

        Some(T::from_le_bytes(&self.bytes[start..end]))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = (self.bytes.len() / T::SIZE).saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl<'a, T: LeInt> ExactSizeIterator for ChunkIter<'a, T> {}


/// Iterator over exact, complete chunks.
pub struct ExactChunks<'view, 'data, T: LeInt, const N: usize> {
    view: &'view ChunkView<'data, T, N>,
    index: usize,
}

impl<'view, 'data, T: LeInt, const N: usize> Iterator for ExactChunks<'view, 'data, T, N> {
    type Item = Chunk<'data, T>;

    fn next(&mut self) -> Option<Self::Item> {
        let result = self.view.get(self.index)?;
        self.index += 1;
        Some(result)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.view.complete_len().saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl<'view, 'data, T: LeInt, const N: usize> ExactSizeIterator
    for ExactChunks<'view, 'data, T, N>
{
}


/// Iterator that yields complete chunks plus a zero-padded final chunk.
pub struct PaddedChunks<'view, 'data, T: LeInt, const N: usize> {
    view: &'view ChunkView<'data, T, N>,
    index: usize,
}

impl<'view, 'data, T: LeInt, const N: usize> Iterator
    for PaddedChunks<'view, 'data, T, N>
{
    type Item = Chunk<'data, T>;

    fn next(&mut self) -> Option<Self::Item> {
        let chunk_bytes = self.view.chunk_bytes();
        let complete_chunks = self.view.complete_len();
        let remainder = self.view.remainder_len();

        // Normal complete chunk.
        if self.index < complete_chunks {
            let result = self.view.get(self.index);
            self.index += 1;
            return result;
        }

        // No incomplete tail.
        if remainder == 0 || self.index > complete_chunks {
            return None;
        }

        // We are at the incomplete tail.
        let start = complete_chunks * chunk_bytes;
        let tail = &self.view.buf[start..];

        let mut padded = Vec::with_capacity(chunk_bytes);

        // Only this tail is copied.
        padded.extend_from_slice(tail);

        // Only the missing portion is newly allocated/initialized.
        padded.resize(chunk_bytes, 0);

        self.index += 1;

        Some(Chunk::owned(padded))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let complete = self.view.complete_len();

        let total = if self.view.remainder_len() == 0 {
            complete
        } else {
            complete + 1
        };

        let remaining = total.saturating_sub(self.index);

        (remaining, Some(remaining))
    }
}


/// Same as PaddedChunks, but also reports the number of padding bytes.
pub struct PaddedChunksWithLen<'view, 'data, T: LeInt, const N: usize> {
    inner: PaddedChunks<'view, 'data, T, N>,
}

impl<'view, 'data, T: LeInt, const N: usize> Iterator
    for PaddedChunksWithLen<'view, 'data, T, N>
{
    type Item = (Chunk<'data, T>, usize);

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.inner.index;

        let result = self.inner.next()?;

        let padding = if index == self.inner.view.complete_len() {
            self.inner.view.padding_len()
        } else {
            0
        };

        Some((result, padding))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<'view, 'data, T: LeInt, const N: usize> ExactSizeIterator
    for PaddedChunksWithLen<'view, 'data, T, N>
{
}

pub struct UnexactChunks<'view, 'data, T: LeInt, const N: usize> {
    view: &'view ChunkView<'data, T, N>,
    index: usize,
}

impl<'view, 'data, T: LeInt, const N: usize> Iterator
    for UnexactChunks<'view, 'data, T, N>
{
    type Item = Vec<T>;

    fn next(&mut self) -> Option<Self::Item> {
        let chunk_bytes = self.view.chunk_bytes();
        let start = self.index.checked_mul(chunk_bytes)?;

        if start >= self.view.buf.len() {
            return None;
        }

        let end = (start + chunk_bytes).min(self.view.buf.len());
        let bytes = &self.view.buf[start..end];

        self.index += 1;

        Some(
            bytes
                .chunks_exact(T::SIZE)
                .map(T::from_le_bytes)
                .collect()
        )
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let total = if self.view.buf.is_empty() {
            0
        } else {
            (self.view.buf.len() + self.view.chunk_bytes() - 1)
                / self.view.chunk_bytes()
        };

        let remaining = total.saturating_sub(self.index);

        (remaining, Some(remaining))
    }
}

impl<'view, 'data, T: LeInt, const N: usize> ExactSizeIterator
    for UnexactChunks<'view, 'data, T, N>
{
}

pub struct PkcsChunks<'view, 'data, T: LeInt, const N: usize> {
    view: &'view ChunkView<'data, T, N>,
    index: usize,
}

impl<'view, 'data, T: LeInt, const N: usize> Iterator
    for PkcsChunks<'view, 'data, T, N>
{
    type Item = Chunk<'data, T>;

    fn next(&mut self) -> Option<Self::Item> {
        let chunk_bytes = self.view.chunk_bytes();
        let complete = self.view.complete_len();
        let remainder = self.view.remainder_len();

        // First return all complete original chunks.
        if self.index < complete {
            let result = self.view.get(self.index);
            self.index += 1;
            return result;
        }

        // If the input was already exactly aligned, we still need
        // one complete padding block.
        //
        // If there was a remainder, this is the padded final block.
        let padding = if remainder == 0 {
            chunk_bytes
        } else {
            chunk_bytes - remainder
        };

        // There is exactly one padded block after the complete blocks.
        if self.index > complete {
            return None;
        }

        let start = complete * chunk_bytes;
        let tail = &self.view.buf[start..];

        let padding_byte = padding as u8;

        let mut padded = Vec::with_capacity(chunk_bytes);

        // Original bytes.
        padded.extend_from_slice(tail);

        // PKCS#7 padding.
        padded.resize(chunk_bytes, padding_byte);

        self.index += 1;

        Some(Chunk::owned(padded))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let complete = self.view.complete_len();

        // PKCS always adds one block, even when already aligned.
        let total = complete + 1;

        let remaining = total.saturating_sub(self.index);

        (remaining, Some(remaining))
    }
}

impl<'view, 'data, T: LeInt, const N: usize> ExactSizeIterator
    for PkcsChunks<'view, 'data, T, N>
{
}


// ------------------------------------------------------------
// Tests
// ------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // ------------------------------------------------------------
    // Construction and basic metadata
    // ------------------------------------------------------------

    #[test]
    fn new_reports_basic_metadata_for_u32_chunks_of_four() {
        let data = [0u8; 40];
        let view = ChunkView::<u32, 4>::new(&data);

        assert!(!view.is_empty());
        assert_eq!(view.chunk_len(), 4);
        assert_eq!(view.chunk_bytes(), 16);
        assert_eq!(view.byte_len(), 40);
        assert_eq!(view.complete_len(), 2);
        assert_eq!(view.remainder_len(), 8);
        assert_eq!(view.padding_len(), 8);
    }

    #[test]
    fn empty_input_has_no_chunks_or_remainder() {
        let data: [u8; 0] = [];
        let view = ChunkView::<u64, 8>::new(&data);

        assert!(view.is_empty());
        assert_eq!(view.byte_len(), 0);
        assert_eq!(view.complete_len(), 0);
        assert_eq!(view.remainder_len(), 0);
        assert_eq!(view.padding_len(), 0);
        assert_eq!(view.chunk_len(), 8);
        assert_eq!(view.chunk_bytes(), 64);
    }

    // ------------------------------------------------------------
    // Complete chunk access
    // ------------------------------------------------------------

    #[test]
    fn get_returns_complete_chunks_and_rejects_incomplete_tail() {
        let data = [
            0x00, 0x01, 0x02, 0x03,
            0x04, 0x05, 0x06, 0x07,
            0x08, 0x09,
            0x0a, 0x0b,
        ];

        let view = ChunkView::<u8, 4>::new(&data);

        assert_eq!(view.complete_len(), 3);
        assert_eq!(view.remainder_len(), 0);

        let chunk0 = view.get(0).unwrap();
        let chunk1 = view.get(1).unwrap();
        let chunk2 = view.get(2).unwrap();

        assert_eq!(chunk0.as_bytes(), &[0, 1, 2, 3]);
        assert_eq!(chunk1.as_bytes(), &[4, 5, 6, 7]);
        assert_eq!(chunk2.as_bytes(), &[8, 9, 10, 11]);

        assert!(chunk0.is_borrowed());
        assert!(!chunk0.is_owned());

        assert!(view.get(3).is_none());
        assert!(view.get(usize::MAX).is_none());
    }

    #[test]
    fn get_handles_incomplete_tail() {
        let data = [
            0x10, 0x11, 0x12, 0x13,
            0x20, 0x21,
        ];

        let view = ChunkView::<u8, 4>::new(&data);

        assert_eq!(view.complete_len(), 1);
        assert_eq!(view.remainder_len(), 2);
        assert_eq!(view.padding_len(), 2);

        let first = view.get(0).unwrap();

        assert_eq!(first.as_bytes(), &[0x10, 0x11, 0x12, 0x13]);
        assert!(first.is_borrowed());

        // The incomplete tail is not returned by get().
        assert!(view.get(1).is_none());
    }

    // ------------------------------------------------------------
    // Little-endian decoding
    // ------------------------------------------------------------

    #[test]
    fn u16_values_are_decoded_as_little_endian() {
        let data = [
            0x34, 0x12,
            0x78, 0x56,
            0xbc, 0x9a,
            0xf0, 0xde,
        ];

        let view = ChunkView::<u16, 4>::new(&data);

        let chunk = view.exact().next().unwrap();

        assert_eq!(
            chunk.iter().collect::<Vec<_>>(),
            vec![
                0x1234,
                0x5678,
                0x9abc,
                0xdef0,
            ]
        );
    }

    #[test]
    fn u32_values_are_decoded_as_little_endian() {
        let data = [
            0x78, 0x56, 0x34, 0x12,
            0xef, 0xcd, 0xab, 0x90,
            0x44, 0x33, 0x22, 0x11,
            0x88, 0x77, 0x66, 0x55,
        ];

        let view = ChunkView::<u32, 4>::new(&data);

        let chunk = view.exact().next().unwrap();

        assert_eq!(
            chunk.iter().collect::<Vec<_>>(),
            vec![
                0x12345678,
                0x90abcdef,
                0x11223344,
                0x55667788,
            ]
        );
    }

    #[test]
    fn u64_get_decodes_individual_values() {
        let values = [
            0x0102030405060708u64,
            0x1122334455667788u64,
            0x99aabbccddeeff00u64,
            0xfedcba9876543210u64,
        ];

        let mut data = Vec::new();

        for value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }

        let view = ChunkView::<u64, 4>::new(&data);
        let chunk = view.get(0).unwrap();

        assert_eq!(chunk.len(), 4);

        for (index, expected) in values.iter().enumerate() {
            assert_eq!(chunk.get(index), Some(*expected));
        }

        assert_eq!(chunk.get(4), None);
        assert_eq!(chunk.get(usize::MAX), None);
    }

    #[test]
    fn u128_values_are_decoded_as_little_endian() {
        let values = [
            0x112233445566778899aabbccddeeff00u128,
            0xffeeddccbbaa99887766554433221100u128,
        ];

        let mut data = Vec::new();

        for value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }

        let view = ChunkView::<u128, 2>::new(&data);
        let chunk = view.exact().next().unwrap();

        assert_eq!(
            chunk.iter().collect::<Vec<_>>(),
            values.to_vec()
        );
    }

    // ------------------------------------------------------------
    // Chunk lengths and byte access
    // ------------------------------------------------------------

    #[test]
    fn chunk_len_and_byte_len_are_consistent_for_eight_values() {
        let data = [0u8; 64];
        let view = ChunkView::<u64, 8>::new(&data);

        assert_eq!(view.chunk_len(), 8);
        assert_eq!(view.chunk_bytes(), 64);
        assert_eq!(view.complete_len(), 1);

        let chunk = view.get(0).unwrap();

        assert_eq!(chunk.len(), 8);
        assert_eq!(chunk.byte_len(), 64);
        assert!(!chunk.is_empty());
        assert!(chunk.is_borrowed());
        assert_eq!(chunk.as_bytes(), &data);
    }

    #[test]
    fn empty_chunk_is_reported_correctly() {
        let data: [u8; 0] = [];
        let view = ChunkView::<u8, 8>::new(&data);

        assert!(view.is_empty());

        assert_eq!(view.exact().count(), 0);
        assert_eq!(view.zero_pad().count(), 0);
        assert_eq!(view.zero_pad_with_len().count(), 0);
    }

    // ------------------------------------------------------------
    // Exact iterator
    // ------------------------------------------------------------

    #[test]
    fn exact_iterates_all_complete_chunks() {
        let data: Vec<u8> = (0..32).collect();

        let view = ChunkView::<u8, 8>::new(&data);

        let mut iter = view.exact();

        assert_eq!(iter.len(), 4);

        assert_eq!(
            iter.next().unwrap().as_bytes(),
            &[0, 1, 2, 3, 4, 5, 6, 7]
        );

        assert_eq!(iter.len(), 3);

        assert_eq!(
            iter.next().unwrap().as_bytes(),
            &[8, 9, 10, 11, 12, 13, 14, 15]
        );

        assert_eq!(iter.len(), 2);

        assert_eq!(
            iter.next().unwrap().as_bytes(),
            &[16, 17, 18, 19, 20, 21, 22, 23]
        );

        assert_eq!(iter.len(), 1);

        assert_eq!(
            iter.next().unwrap().as_bytes(),
            &[24, 25, 26, 27, 28, 29, 30, 31]
        );

        assert_eq!(iter.len(), 0);
        assert!(iter.next().is_none());
    }

    #[test]
    fn exact_iterator_is_exact_size() {
        let data = [0u8; 32];
        let view = ChunkView::<u8, 8>::new(&data);

        let iter = view.exact();

        assert_eq!(iter.size_hint(), (4, Some(4)));
        assert_eq!(iter.len(), 4);
    }

    // ------------------------------------------------------------
    // Chunk iterator
    // ------------------------------------------------------------

    #[test]
    fn chunk_iterator_has_correct_size_hint() {
        let data = [0u8; 32];
        let view = ChunkView::<u32, 8>::new(&data);

        let chunk = view.get(0).unwrap();
        let mut iter = chunk.iter();

        assert_eq!(iter.len(), 8);
        assert_eq!(iter.size_hint(), (8, Some(8)));

        iter.next();

        assert_eq!(iter.len(), 7);
        assert_eq!(iter.size_hint(), (7, Some(7)));

        for _ in 0..7 {
            iter.next();
        }

        assert_eq!(iter.len(), 0);
        assert!(iter.next().is_none());
    }

    #[test]
    fn chunk_supports_into_iterator_by_reference() {
        let values = [
            0x01020304u32,
            0x05060708u32,
            0x090a0b0cu32,
            0x0d0e0f10u32,
        ];

        let mut data = Vec::new();

        for value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }

        let view = ChunkView::<u32, 4>::new(&data);
        let chunk = view.get(0).unwrap();

        let result: Vec<u32> = (&chunk).into_iter().collect();

        assert_eq!(result, values);
    }

    // ------------------------------------------------------------
    // Zero padding
    // ------------------------------------------------------------

    #[test]
    fn zero_pad_does_not_create_extra_chunk_when_evenly_divisible() {
        let data: Vec<u8> = (0..32).collect();

        let view = ChunkView::<u8, 8>::new(&data);

        let chunks: Vec<_> = view.zero_pad().collect();

        assert_eq!(chunks.len(), 4);

        for (index, chunk) in chunks.iter().enumerate() {
            assert!(chunk.is_borrowed());
            assert!(!chunk.is_owned());

            let start = index * 8;
            assert_eq!(
                chunk.as_bytes(),
                &data[start..start + 8]
            );
        }
    }

    #[test]
    fn zero_pad_adds_zeroes_to_incomplete_final_chunk() {
        let data: Vec<u8> = (0..22).collect();

        let view = ChunkView::<u8, 8>::new(&data);

        assert_eq!(view.complete_len(), 2);
        assert_eq!(view.remainder_len(), 6);
        assert_eq!(view.padding_len(), 2);

        let chunks: Vec<_> = view.zero_pad().collect();

        assert_eq!(chunks.len(), 3);

        assert_eq!(
            chunks[0].as_bytes(),
            &[0, 1, 2, 3, 4, 5, 6, 7]
        );

        assert_eq!(
            chunks[1].as_bytes(),
            &[8, 9, 10, 11, 12, 13, 14, 15]
        );

        assert_eq!(
            chunks[2].as_bytes(),
            &[16, 17, 18, 19, 20, 21, 0, 0]
        );

        assert!(chunks[0].is_borrowed());
        assert!(chunks[1].is_borrowed());

        assert!(!chunks[2].is_borrowed());
        assert!(chunks[2].is_owned());
    }

    #[test]
    fn zero_pad_works_with_chunk_len_eight() {
        let data: Vec<u8> = (0..35).collect();

        let view = ChunkView::<u8, 8>::new(&data);

        assert_eq!(view.complete_len(), 4);
        assert_eq!(view.remainder_len(), 3);
        assert_eq!(view.padding_len(), 5);

        let chunks: Vec<_> = view.zero_pad().collect();

        assert_eq!(chunks.len(), 5);

        assert_eq!(
            chunks[4].as_bytes(),
            &[32, 33, 34, 0, 0, 0, 0, 0]
        );
    }

    // ------------------------------------------------------------
    // Zero padding with padding length
    // ------------------------------------------------------------

    #[test]
    fn zero_pad_with_len_reports_padding_correctly() {
        let data: Vec<u8> = (0..22).collect();

        let view = ChunkView::<u8, 4>::new(&data);

        let chunks: Vec<_> = view
            .zero_pad_with_len()
            .map(|(chunk, padding)| {
                (chunk.as_bytes().to_vec(), padding)
            })
            .collect();

        assert_eq!(
            chunks,
            vec![
                (vec![0, 1, 2, 3], 0),
                (vec![4, 5, 6, 7], 0),
                (vec![8, 9, 10, 11], 0),
                (vec![12, 13, 14, 15], 0),
                (vec![16, 17, 18, 19], 0),
                (vec![20, 21, 0, 0], 2),
            ]
        );
    }

    #[test]
    fn zero_pad_with_len_reports_zero_for_complete_input() {
        let data: Vec<u8> = (0..32).collect();

        let view = ChunkView::<u8, 8>::new(&data);

        let result: Vec<usize> = view
            .zero_pad_with_len()
            .map(|(_, padding)| padding)
            .collect();

        assert_eq!(result, vec![0, 0, 0, 0]);
    }

    // #[test]
    // fn padded_iterator_is_exact_size() {
    //     let data = [0u8; 35];
    //     let view = ChunkView::<u8>::new(&data, 8);

    //     let iter = view.zero_pad();

    //     assert_eq!(iter.len(), 5);
    //     assert_eq!(iter.size_hint(), (5, Some(5)));
    // }

    #[test]
    fn padded_with_len_iterator_is_exact_size() {
        let data = [0u8; 35];
        let view = ChunkView::<u8, 8>::new(&data);

        let iter = view.zero_pad_with_len();

        assert_eq!(iter.len(), 5);
        assert_eq!(iter.size_hint(), (5, Some(5)));
    }

    // ------------------------------------------------------------
    // Typed zero-padding
    // ------------------------------------------------------------

    #[test]
    fn zero_pad_preserves_complete_u32_values_and_pads_final_value() {
        let values = [
            0x11223344u32,
            0x55667788u32,
            0x99aabbccu32,
        ];

        let mut data = Vec::new();

        for value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }

        // Remove the last byte, leaving an incomplete u32.
        data.pop();

        let view = ChunkView::<u32, 2>::new(&data);

        assert_eq!(view.chunk_bytes(), 8);
        assert_eq!(view.complete_len(), 1);
        assert_eq!(view.remainder_len(), 3);
        assert_eq!(view.padding_len(), 5);

        let chunks: Vec<_> = view.zero_pad().collect();

        assert_eq!(chunks.len(), 2);

        assert_eq!(
            chunks[0].iter().collect::<Vec<_>>(),
            vec![
                0x11223344,
                0x55667788,
            ]
        );

        // The final bytes are:
        //
        // cc bb aa 00 00 00 00 00
        //
        // interpreted as two little-endian u32 values.
        assert_eq!(
            chunks[1].iter().collect::<Vec<_>>(),
            vec![
                0x00aabbcc,
                0x00000000,
            ]
        );

        assert!(chunks[0].is_borrowed());
        assert!(chunks[1].is_owned());
    }

    // ------------------------------------------------------------
    // Exact vs padded behavior
    // ------------------------------------------------------------

    #[test]
    #[should_panic(expected = "not divisible by chunk size")]
    fn exact_panics_when_input_is_not_divisible() {
        let data = [0u8; 10];
        let view = ChunkView::<u8, 4>::new(&data);

        let _ = view.exact();
    }

    #[test]
    fn exact_accepts_input_divisible_into_eight_byte_chunks() {
        let data = [0u8; 64];
        let view = ChunkView::<u8, 8>::new(&data);

        assert_eq!(view.exact().count(), 8);
    }

    // ------------------------------------------------------------
    // Unexact block returns
    // ------------------------------------------------------------

    #[test]
    fn unexact_includes_incomplete_final_chunk_without_padding() {
        let data = [
            1u32.to_le_bytes(),
            2u32.to_le_bytes(),
            3u32.to_le_bytes(),
            4u32.to_le_bytes(),
            5u32.to_le_bytes(),
            6u32.to_le_bytes(),
            7u32.to_le_bytes(),
        ]
        .concat();

        let view = ChunkView::<u32, 4>::new(&data);

        let chunks: Vec<Vec<u32>> = view.unexact().collect();

        assert_eq!(
            chunks,
            vec![
                vec![1, 2, 3, 4],
                vec![5, 6, 7],
            ]
        );
    }

    #[test]
    fn unexact_has_no_extra_chunk_when_input_is_aligned() {
        let data = [
            1u32.to_le_bytes(),
            2u32.to_le_bytes(),
            3u32.to_le_bytes(),
            4u32.to_le_bytes(),
        ]
        .concat();

        let view = ChunkView::<u32, 4>::new(&data);

        let chunks: Vec<Vec<u32>> = view.unexact().collect();

        assert_eq!(
            chunks,
            vec![
                vec![1, 2, 3, 4],
            ]
        );
    }

    #[test]
    fn unexact_empty_input_is_empty() {
        let data: &[u8] = &[];

        let view = ChunkView::<u32, 4>::new(data);

        let chunks: Vec<Vec<u32>> = view.unexact().collect();

        assert!(chunks.is_empty());
    }

    #[test]
    fn unexact_can_be_called_multiple_times() {
        let data = [
            1u32.to_le_bytes(),
            2u32.to_le_bytes(),
            3u32.to_le_bytes(),
        ]
        .concat();

        let view = ChunkView::<u32, 2>::new(&data);

        let first: Vec<Vec<u32>> = view.unexact().collect();
        let second: Vec<Vec<u32>> = view.unexact().collect();

        assert_eq!(first, second);
    }

    // ------------------------------------------------------------
    // PKCS7-style padding
    // ------------------------------------------------------------

    #[test]
    fn pkcs_pads_incomplete_final_chunk() {
        let data = [1u8, 2, 3];

        let view = ChunkView::<u8, 4>::new(&data);

        let chunks: Vec<Vec<u8>> = view
            .pkcs()
            .map(|chunk| chunk.iter().collect())
            .collect();

        assert_eq!(
            chunks,
            vec![
                vec![1, 2, 3, 1],
            ]
        );
    }

    #[test]
    fn pkcs_padding_value_equals_padding_length() {
        let data = [1u8, 2];

        let view = ChunkView::<u8, 4>::new(&data);

        let chunk = view.pkcs().next().unwrap();

        assert_eq!(
            chunk.iter().collect::<Vec<_>>(),
            vec![1, 2, 2, 2]
        );
    }

    #[test]
    fn pkcs_adds_full_block_when_input_is_already_aligned() {
        let data = [1u8, 2, 3, 4];

        let view = ChunkView::<u8, 4>::new(&data);

        let chunks: Vec<Vec<u8>> = view
            .pkcs()
            .map(|chunk| chunk.iter().collect())
            .collect();

        assert_eq!(
            chunks,
            vec![
                vec![1, 2, 3, 4],
                vec![4, 4, 4, 4],
            ]
        );
    }

    #[test]
    fn pkcs_empty_input_produces_full_padding_block() {
        let data: &[u8] = &[];

        let view = ChunkView::<u8, 4>::new(data);

        let chunks: Vec<Vec<u8>> = view
            .pkcs()
            .map(|chunk| chunk.iter().collect())
            .collect();

        assert_eq!(
            chunks,
            vec![
                vec![4, 4, 4, 4],
            ]
        );
    }

    #[test]
    fn pkcs_only_owns_the_padded_final_chunk() {
        let data = [1u8, 2, 3, 4, 5];

        let view = ChunkView::<u8, 4>::new(&data);

        let mut chunks = view.pkcs();

        let first = chunks.next().unwrap();
        assert!(first.is_borrowed());
        assert_eq!(first.as_bytes(), &[1, 2, 3, 4]);

        let second = chunks.next().unwrap();
        assert!(second.is_owned());
        assert_eq!(second.as_bytes(), &[5, 3, 3, 3]);

        assert!(chunks.next().is_none());
    }

    // ------------------------------------------------------------
    // Reconstruction / realistic block-processing simulation
    // ------------------------------------------------------------

    #[test]
    fn string_can_be_processed_in_blocks_and_reconstructed_exactly() {
        //
        // This simulates the way a block-oriented algorithm such as
        // BLAKE3 or ChaCha20 would consume input:
        //
        //   input bytes
        //       ↓
        //   fixed-size blocks
        //       ↓
        //   process each block
        //       ↓
        //   reconstruct/output bytes
        //
        // We deliberately do not implement BLAKE3 or ChaCha20 here.
        // The important property being tested is that ChunkView lets
        // an algorithm consume the original bytes in fixed-size blocks
        // without changing their ordering or contents.
        //
        let input = concat!(
            "The quick brown fox jumps over the lazy dog. ",
            "ChunkView should be able to process this input in ",
            "fixed-size blocks without losing or reordering any bytes. ",
            "This is deliberately longer than one or two chunks."
        );

        let input_bytes = input.as_bytes();

        // Eight-byte chunks exercise a reasonably sized block rather
        // than only the tiny chunk sizes used by simpler tests.
        let view = ChunkView::<u32, 8>::new(input_bytes);

        
        let chachablocks: Vec<[u32; 8]> = view
            .zero_pad()
            .map(|chunk| chunk.try_into().unwrap())
            .collect();

        // let chachablocks = String::from_utf8(chachablocks[0][0].as_bytes().to_vec());

        println!("{:?}", chachablocks);

        let mut reconstructed = Vec::with_capacity(input_bytes.len());

        for chunk in view.zero_pad_with_len() {
            let (chunk, padding) = chunk;

            // Simulate an algorithm consuming the complete block.
            //
            // A real block algorithm could turn this into words,
            // feed it into a compression function, XOR it with a
            // keystream, etc.
            // let block: [u32; 8] = chunk.try_into().unwrap();
            let block = chunk.as_bytes();

            if padding == 0 {
                // Complete block: all bytes belong to the input.
                reconstructed.extend_from_slice(block);
            } else {
                // Final block: only the original bytes are retained.
                reconstructed.extend_from_slice(
                    &block[..block.len() - padding]
                );
            }
        }

        assert_eq!(reconstructed, input_bytes);
        assert_eq!(
            String::from_utf8(reconstructed).unwrap(),
            input
        );
    }

    #[test]
    fn typed_block_processing_can_also_be_reconstructed() {
        //
        // This is closer to what a word-oriented primitive might do:
        // consume u32 words from fixed-size blocks, then serialize
        // those words back into bytes.
        //
        let input = concat!(
            "A longer input string used to exercise u32 block processing ",
            "with several complete blocks and a partial final block."
        );

        let input_bytes = input.as_bytes();

        // Four u32 values per block = 16 bytes.
        let view = ChunkView::<u32, 4>::new(input_bytes);

        let mut reconstructed = Vec::with_capacity(input_bytes.len());

        for (chunk, padding) in view.zero_pad_with_len() {
            // Simulate an algorithm reading its message schedule /
            // state input as little-endian u32 words.
            for value in chunk.iter() {
                reconstructed.extend_from_slice(
                    &value.to_le_bytes()
                );
            }

            if padding > 0 {
                reconstructed.truncate(
                    reconstructed.len() - padding
                );
            }
        }

        assert_eq!(reconstructed, input_bytes);
        assert_eq!(
            String::from_utf8(reconstructed).unwrap(),
            input
        );
    }

    // ------------------------------------------------------------
    // Larger chunk sizes
    // ------------------------------------------------------------

    #[test]
    fn chunk_len_four_processes_multiple_u64_values() {
        let values = [
            0x0000000000000001u64,
            0x1111111111111111u64,
            0x2222222222222222u64,
            0x3333333333333333u64,
            0x4444444444444444u64,
            0x5555555555555555u64,
            0x6666666666666666u64,
            0x7777777777777777u64,
        ];

        let mut data = Vec::new();

        for value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }

        let view = ChunkView::<u64, 4>::new(&data);

        assert_eq!(view.complete_len(), 2);

        let chunks: Vec<Vec<u64>> = view
            .exact()
            .map(|chunk| chunk.iter().collect())
            .collect();

        assert_eq!(
            chunks,
            vec![
                values[0..4].to_vec(),
                values[4..8].to_vec(),
            ]
        );
    }

    #[test]
    fn chunk_len_eight_processes_eight_u32_values_per_block() {
        let values: Vec<u32> = (0..16)
            .map(|value| 0x10000000u32 + value)
            .collect();

        let mut data = Vec::new();

        for value in &values {
            data.extend_from_slice(&value.to_le_bytes());
        }

        let view = ChunkView::<u32, 8>::new(&data);

        assert_eq!(view.chunk_len(), 8);
    }

    // ------------------------------------------------------------
    // Larger chunk sizes
    // ---

    #[test]
    fn reinterpret_u32_as_u64() {
        let data = [
            0x78, 0x56, 0x34, 0x12,
            0xef, 0xcd, 0xab, 0x90,
            0x11, 0x22, 0x33, 0x44,
            0x55, 0x66, 0x77, 0x88,
        ];

        let u32_view = ChunkView::<u32, 4>::new(&data);

        let u64_view = u32_view.reinterpret::<u64, 2>();

        let block = u64_view.exact().next().unwrap();

        assert_eq!(
            block.iter().collect::<Vec<_>>(),
            vec![
                0x90abcdef12345678,
                0x8877665544332211,
            ]
        );
    }

    #[test]
    fn reinterpret_u32_as_u16() {
        let data = [
            0x78, 0x56, 0x34, 0x12,
            0xef, 0xcd, 0xab, 0x90,
        ];

        let u32_view = ChunkView::<u32, 2>::new(&data);

        let u16_view = u32_view.reinterpret::<u16, 4>();

        let block = u16_view.exact().next().unwrap();

        assert_eq!(
            block.iter().collect::<Vec<_>>(),
            vec![
                0x5678,
                0x1234,
                0xcdef,
                0x90ab,
            ]
        );
    }

    #[test]
    fn reinterpret_can_change_chunk_geometry() {
        let data = [0u8; 32];

        let original = ChunkView::<u32, 8>::new(&data);

        // Original: 8 × 4 = 32 bytes
        // New:      3 × 8 = 24 bytes
        let reinterpreted = original.reinterpret::<u64, 3>();

        assert_eq!(original.chunk_bytes(), 32);
        assert_eq!(reinterpreted.chunk_bytes(), 24);

        assert_eq!(original.complete_len(), 1);
        assert_eq!(reinterpreted.complete_len(), 1);

        assert_eq!(reinterpreted.remainder_len(), 8);
    }

    #[test]
    fn reinterpret_does_not_consume_original_view() {
        let data = [
            0x78, 0x56, 0x34, 0x12,
            0xef, 0xcd, 0xab, 0x90,
        ];

        let view = ChunkView::<u32, 2>::new(&data);

        let u64_view = view.reinterpret::<u64, 1>();

        let original = view.exact().next().unwrap();
        let reinterpreted = u64_view.exact().next().unwrap();

        assert_eq!(
            original.iter().collect::<Vec<_>>(),
            vec![0x12345678, 0x90abcdef]
        );

        assert_eq!(
            reinterpreted.iter().collect::<Vec<_>>(),
            vec![0x90abcdef12345678]
        );
    }


}