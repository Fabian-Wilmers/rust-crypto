use std::borrow::Cow;
use std::convert::TryFrom;
use std::convert::TryInto;

// pub fn enblock<T, const N: usize>(input: &[u8]) -> Vec<[T; N]>
//     where T: Word + Clone + TryFrom<usize>, T::Error: std::fmt::Debug
// {
//     let mut bytes = input.to_vec()
//     if size_of::<T>() != 1 {
//         bytes = enpad(bytes, size_of::<T>())
//     }

//     let blocks: Vec<[T; N]> = enpad(data, N)
//     .chunks_exact(N)                         // split the T's into the desired N to make up the blocks
//     .map(|chunk| {
//             chunk.try_into().unwrap()
//         })
//     .collect();

//     blocks
// }

// pub fn enblock2<const N: usize>(input: &[u8]) -> Vec<Cow<'_, [u8; N]>>
// // where T: Word + Clone + TryFrom<usize>, T::Error: std::fmt::Debug
// {
//     // let block_byte_size = size_of::<T>() * N;
//     let foo = input
//         .chunks(N)
//         .map(|chunk| {
//             if chunk.len() == N {
//                 let array: &[u8; N] = chunk.try_into().unwrap();
//                 Cow::Borrowed(array)
//             } else {
//                 // Cow::Owned(enpad(chunk.to_vec(), N))
//                 let mut bar: [u8; N] = [0; N];
//                 bar.copy_from_slice(chunk);
//                 Cow::Owned(bar)
//             }
//         })
//         .collect::<Vec<_>>();

//     foo
// }

/// Takes arbitrary length input reference and squeezes it into user-defined &[T;N].
/// The last block gets padded if it doesn't fit in the structure.
/// ```
/// use rust_crypto::blocking::blockify;
/// use std::borrow::Cow;
/// 
/// let data: &[u8] = &[0, 1, 2, 3, 4];
/// let output = blockify::<2>(&data)
///     .into_iter()
///     .map(Cow::into_owned)
///     .collect::<Vec<_>>();
/// assert_eq!(output, vec!([0u8, 1], [2, 3], [4, 0]));
/// ```
pub fn blockify<const N: usize>(input: &[u8]) -> Vec<Cow<'_, [u8; N]>>
// where T: Word + Clone + TryFrom<usize>, T::Error: std::fmt::Debug
{
    let mut return_value = Vec::new();
    // let block_byte_size = size_of::<T>() * N;
    let (blocks, last) = input.as_chunks::<N>();
    return_value.reserve(blocks.len() + if last.is_empty() { 0 } else { 1 });

    for block in blocks {
        // Cow is used because the last block may or may not needs to be padded,
        // and the full-sized blocks should ideally not get copied.
        return_value.push(Cow::Borrowed(block));
    }
    if !last.is_empty() {
        let mut owned: [u8; N] = [0; N];
        owned[..last.len()].copy_from_slice(last);
        return_value.push(Cow::Owned(owned));
    }
    return_value
}

/// Takes arbitrary length input reference and squeezes it into user-defined &[T;N].
/// The last block gets padded if it doesn't fit in the structure.
/// ```
/// use rust_crypto::blocking::blockify;
/// use std::borrow::Cow;
/// 
/// let data: &[u8] = &[0, 1, 2, 3, 4];
/// let output = blockify::<2>(&data)
///     .into_iter()
///     .map(Cow::into_owned)
///     .collect::<Vec<_>>();
/// assert_eq!(output, vec!([0u8, 1], [2, 3], [4, 0]));
/// ```
// pub fn blockify_generic<T, const N: usize>(input: &[u8]) -> Vec<Cow<'_, [T; N]>>
//     where T: Sized
// // where T: Word + Clone + TryFrom<usize>, T::Error: std::fmt::Debug
// {
//     let mut return_value = Vec::new();
//     let block_byte_size = size_of::<T>() * N;
//     let (blocks, last) = input.as_chunks::<{size_of::<T>() * N}>();
//     return_value.reserve(blocks.len() + if last.is_empty() { 0 } else { 1 });

//     for block in blocks {
//         // Cow is used because the last block may or may not needs to be padded,
//         // and the full-sized blocks should ideally not get copied.
//         return_value.push(Cow::Borrowed(block));
//     }
//     if !last.is_empty() {
//         let mut owned: [u8; N] = [0; N];
//         owned[..last.len()].copy_from_slice(last);
//         return_value.push(Cow::Owned(owned));
//     }
//     return_value
// }


pub fn bytes_to_type<T>(input: Vec<u8>) -> Vec<T>
where T: Word
{
    // let (prefix, middle, suffix) = unsafe { input.align_to::<T>() };

    // if prefix.is_empty() && suffix.is_empty() {
    //     Some(middle)
    // } else {
    //     None
    // }

    input
        .chunks_exact(size_of::<T>())       // convert the bytes into the desired T
        .map(T::from_le_bytes)                      // kinda unhapyp that I had to re-implement from_le_bytes in a custom trait, I wish I was able to restrict the where clause for T somehow to use the native from_le_bytes function of the unsigned ints (but als wouldn't work for u8)
        .collect()
}

pub fn type_to_bytes<T>(input: Vec<T>) -> Vec<u8>
where T: Word
{
    input.iter().flat_map(|n| n.to_le_bytes()).collect()
}

// pub fn deblock<T, const N: usize>(input: Vec<[T; N]>) -> Vec<u8>
//     where T: Word + Clone + TryFrom<usize>, T::Error: std::fmt::Debug, usize: TryFrom<T>
// {
//     let mut data: Vec<u8> = Vec::new();

//     for (i, block) in input.iter().enumerate() {
//         let is_last = i == input.len() -1;

//         let mut current_block: Vec<T> = block.to_vec();

//         if is_last { current_block = depad(current_block); }        // if there were padding T's added to the last block, remove

//         let mut current_block = type_to_bytes(current_block);
//         /*
//         let mut current_block: Vec<u8> = unsafe { // convert T to bytes
//             slice::from_raw_parts(
//                 current_block.as_ptr().cast::<u8>(),
//                 current_block.len() * mem::size_of::<T>(),
//             )}.to_vec();
//         */
//         if is_last && current_block.len() != 0 {                          // if it's the last T and there is some byte-level-padding, remove
//             let byte_pad = current_block[current_block.len() -1] as usize;
//             current_block = current_block[..current_block.len() - byte_pad].to_vec();
//         }
//         else if is_last { break; }                                        // If it's the last block, but it's full of padding, discard

//         data.extend_from_slice(&current_block);
//     }
//     data
// }

fn enpad<T>(mut input: Vec<T>, count: usize) -> Vec<T>
where
    T: Clone + TryFrom<usize>,
    T::Error: std::fmt::Debug,
{
    let pad = count - (input.len() % count);

    input.resize(input.len() + pad, T::try_from(pad).unwrap());

    input
}

fn depad<T>(input: Vec<T>) -> Vec<T>
where
    T: Copy + Clone + TryFrom<usize>,
    T::Error: std::fmt::Debug,
    usize: TryFrom<T>,
{
    let pad = usize::try_from(input[input.len() - 1]).unwrap_or_default(); // I know this is unclean, this might fail silently

    let (output, _rest) = input.split_at(input.len() - pad);

    output.to_vec()
}

// Use control + Shift + 7 to uncomment code

pub trait Word: Copy + Default { 
    fn from_le_bytes(bytes: &[u8]) -> Self; 
    fn to_le_bytes(self) -> Vec<u8>;
}


impl Word for u8 {
    fn from_le_bytes(input: &[u8]) -> Self {
        let (int_bytes, _rest) = input.split_at(size_of::<u8>());
        //*input = rest;
        u8::from_le_bytes(int_bytes.try_into().unwrap())
    }
    fn to_le_bytes(self) -> Vec<u8> {self.to_le_bytes().to_vec()}
}

impl Word for u32 {
    fn from_le_bytes(input: &[u8]) -> Self {
        let (int_bytes, _rest) = input.split_at(size_of::<u32>());
        //*input = rest;
        u32::from_le_bytes(int_bytes.try_into().unwrap())
    }
    fn to_le_bytes(self) -> Vec<u8> {self.to_le_bytes().to_vec()}
}

impl Word for u64 {
   fn from_le_bytes(input: &[u8]) -> Self {
        let (int_bytes, _rest) = input.split_at(size_of::<u64>());
        u64::from_le_bytes(int_bytes.try_into().unwrap())
    }
    fn to_le_bytes(self) -> Vec<u8> {self.to_le_bytes().to_vec()}
}

impl Word for u128 {
    fn from_le_bytes(input: &[u8]) -> Self {
        let (int_bytes, _rest) = input.split_at(size_of::<u128>());
        u128::from_le_bytes(int_bytes.try_into().unwrap())
    }
    fn to_le_bytes(self) -> Vec<u8> {self.to_le_bytes().to_vec()}
}

// #[test]
// fn padding_works() {
//     let vector: Vec<u8> = [255; 5].to_vec();
//     let padded = enpad(vector.clone(), 8);
//     assert_eq!(padded, [255, 255, 255, 255, 255, 3, 3, 3]);
//     let unpadded = depad(padded);
//     assert_eq!(unpadded, vector);
// }

// #[test]
// fn short_blocks_work() {
//     let payload = "hello".as_bytes();
//     let blocks = enblock::<u32, 4>(payload);
//     let recovered = deblock(blocks);
//     assert_eq!(payload.to_vec(), recovered);
// }

// #[test]
// fn short_u8_blocks_work() {
//     let payload = "hello".as_bytes();
//     let blocks = enblock::<u8, 1>(payload);
//     let recovered = deblock(blocks);
//     assert_eq!(payload.to_vec(), recovered);
// }

// #[test]
// fn short_u64_blocks_work() {
//     let payload = "hello".as_bytes();
//     let blocks = enblock::<u64, 6>(payload);
//     let recovered = deblock(blocks);
//     assert_eq!(payload.to_vec(), recovered);
// }

// #[test]
// fn long_blocks_work() {
//     let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
//     let blocks = enblock::<u32, 4>(payload);
//     let recovered = deblock(blocks);
//     assert_eq!(payload.to_vec(), recovered);
// }

// #[test]
// fn long_u8_blocks_work() {
//     let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
//     let blocks = enblock::<u8, 8>(payload);
//     let recovered = deblock(blocks);
//     assert_eq!(payload.to_vec(), recovered);
// }
// #[test]
// fn long_u128_blocks_work() {
//     let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
//     let blocks = enblock::<u128, 100>(payload);
//     let recovered = deblock(blocks);
//     assert_eq!(payload.to_vec(), recovered);
// }

// #[test]
// fn chacha_static() {
//     let payload = "expand 32-byte k".as_bytes();
//     let blocks = enblock::<u32, 4>(payload);
//     let recovered = deblock(blocks);
//     assert_eq!(payload.to_vec(), recovered);
// }

// #[test]
// fn blocking_test() {
//     let key = blocking::enblock::<u32, 8>("4c!#s}hyANjbj;;BS!9ly2_E_:/y]8W[".as_bytes())[0];
//     let nonce = [52353423 as u32, 34256723 as u32, 8325321 as u32];
//     let mut data = String::from("Hello world how are you doing today, I'm doing really fine. It's a quite beautiful day, a bit too hot for my liking, but what can you do, it is what it is.");
//     let mut data= data.as_bytes().to_vec();
//     let mut data: &mut [u8] = &mut data;
//     //let blocks = blocking::enblock::<u32, 16>(data);
//     let ct = chacha::encrypt(data, key, nonce);
//     println!("CT = {:?}", ct);
//     let pt = chacha::decrypt(ct, key, nonce);
//     //let deblock = blocking::deblock(pt);
//     println!("PT = {:?}", str::from_utf8(pt));
// }
