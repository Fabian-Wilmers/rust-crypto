// use std::ops::Index;

// #[derive(Debug)]
// pub enum ChunkViewError {
//     InvalidLength {
//         buffer_len: usize,
//         chunk_size: usize,
//     },
//     Misaligned {
//         alignment: usize,
//     },
// }

// pub struct ChunkView<'a, T, const N: usize> {
//     chunks: &'a [[T; N]],
// }

// pub struct ChunkViewIterator<'a, 'b, T, const N: usize> {
//     chunk_view: &'a ChunkView<'b, T, const N: usize>,
//     ctr: usize,
// }

// impl<'a, 'b> Iterator for ChunkViewIterator<'a, 'b, T, const N: usize>
// where
//     'a: 'b,
// {
//     type Item = &'b [u8];

//     fn next(&mut self) -> Option<Self::Item> {
//         let r = self.chunk_view.get(self.ctr)?;
//         self.ctr += 1;
//         Some(r)
//     }
// }

// impl<'a, 'b> IntoIterator for &'a ChunkView<'b, T, const N: usize>
// where
//     'a: 'b,
// {
//     type Item = &'b [u8];
//     type IntoIter = ChunkViewIterator<'a, 'b>;

//     fn into_iter(self) -> Self::IntoIter {
//         ChunkViewIterator {
//             chunk_view: self,
//             ctr: 0,
//         }
//     }
// }

// impl<'a, T, const N: usize> ChunkView<'a, T, N> {
//     #[cfg(target_endian = "little")]  
//     pub fn new(buf: &'a [u8]) -> Result<Self, ChunkViewError> {
//         let chunk_size = size_of::<T>() * N;

//         if buf.len() % chunk_size != 0 {
//             return Err(ChunkViewError::InvalidLength {
//                 buffer_len: buf.len(),
//                 chunk_size,
//             });
//         }

//         let ptr = buf.as_ptr();

//         let chunks = unsafe {
//             std::slice::from_raw_parts(
//             ptr.cast::<[T; N]>(),
//             buf.len(),
//         )};

//         Ok(Self { chunks })

//         // assert!(chunk_len > 0, "chunk_len is 0");
//         // assert!(
//         //     buf.len() % chunk_len == 0,
//         //     "buffer sized {} does not evenly divide into chunks of length {}",
//         //     buf.len(),
//         //     chunk_len
//         // );
//         // ChunkView { buf, chunk_len }
//     }

//     pub fn get(&self, index: usize) -> Option<&[T; N]> {
//         self.chunks.get(index)
//         // let a = index * self.chunk_len;
//         // let b = a + self.chunk_len;

//         // let good = b <= self.buf.len();
//         // good.then(|| &self.buf[a..b])
//     }


//     pub fn len(&self) -> usize {
//         self.chunks.len()
//     }

//     pub fn is_empty(&self) -> bool {
//         self.chunks.len() == 0
//     }

//     pub fn last(&self) -> Option<&[T; N]> {
//         self.get(self.len() - 1)
//     }

//     pub fn iter(&self) -> ChunkViewIterator<'_, 'a> {
//         ChunkViewIterator {
//             chunk_view: self,
//             ctr: 0,
//         }
//     }

// }

// impl Index<usize> for ChunkView<'_, T, N> {
//     type Output = [u8];

//     fn index(&self, index: usize) -> &Self::Output {
//         self.get(index).expect("Index out of bounds")
//     }
// }

// #[test]
// fn iterator_test(){
//     let chunk_view = ChunkView::<u8, 2>::new(&[0, 1, 2, 3, 4, 5]).unwrap();
//     for chunk in &chunk_view {
//         assert!(chunk.len() == 2)
//     }
// }

use std::mem::{align_of, size_of};

#[derive(Debug)]
pub enum ChunkViewError {
    InvalidLength {
        buffer_len: usize,
        chunk_size: usize,
    },
    Misaligned {
        alignment: usize,
    },
}

pub struct ChunkView<'a, T, const N: usize> {
    chunks: &'a [[T; N]],
}

impl<'a, T, const N: usize> ChunkView<'a, T, N> {
    pub fn new(buf: &'a [u8]) -> Result<Self, ChunkViewError> {
        let chunk_size = size_of::<T>() * N;

        if buf.len() % chunk_size != 0 {
            return Err(ChunkViewError::InvalidLength {
                buffer_len: buf.len(),
                chunk_size,
            });
        }

        let ptr = buf.as_ptr();

        if !(ptr as usize).is_multiple_of(align_of::<[T; N]>()) {
            return Err(ChunkViewError::Misaligned {
                alignment: align_of::<[T; N]>(),
            });
        }

        let len = buf.len() / chunk_size;

        // SAFETY:
        //
        // - We checked that the pointer has the required alignment.
        // - We checked that the buffer length is an exact multiple
        //   of the size of [T; N].
        // - [T; N] occupies exactly size_of::<T>() * N bytes.
        // - The resulting slice has the same lifetime as `buf`.
        let chunks = unsafe {
            std::slice::from_raw_parts(
                ptr.cast::<[T; N]>(),
                len,
            )
        };

        Ok(Self { chunks })
    }

    pub fn get(&self, index: usize) -> Option<&[T; N]> {
        self.chunks.get(index)
    }

    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'a, [T; N]> {
        self.chunks.iter()
    }
}

// #[test]
// fn generic_test() {
//     let bytes: &[u8] = "XSH1Tha6nwEEauCH4Xa217ZgFNVS3kX5E2yJ5AcJUUTj3c84PeXP7wq1Q6QFRx3W1mOTamT6ctfdV0AuRWWdYh6DBR80ewdJydGahiGDgvtKuQdtiHoVF6bWlvMT9DUEZKWZIw2QJZSkFh1BfpDh7CslaoHBihOYHOcXuQx5MVSudisoqfF7mGbyA9Eee0DrKS5FaWtDwHyGD1j1M5unJHlSE4QAR8pxnv0brCvXNyN7ncXL0ja2LNzGNQdORlkh".as_bytes();

//     let chunks = ChunkView::<u32, 16>::new(bytes).unwrap();

//     println!("{:?}", chunks.chunks);
//     assert_eq!(chunks.len(), 1);
//     for block in chunks.iter() {        
//         assert_eq!(block.len(), 16);
//     }
// }