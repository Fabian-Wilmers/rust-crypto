use std::convert::TryFrom;
use std::convert::TryInto;
use std::{mem, slice};

pub fn enblock<T, const N: usize>(input: &[u8]) -> Vec<[T; N]>
    where T: Word + Clone + TryFrom<usize>, T::Error: std::fmt::Debug
{
    let mut bytes = input.to_vec();
    if size_of::<T>() != 1 {
        bytes = enpad(input.to_vec(), size_of::<T>())
    } // Pad bytes to fit neatly into T (like u32)
    
    let data: Vec<T> = bytes_to_type(bytes);

    let blocks: Vec<[T; N]> = enpad(data, N)
    .chunks_exact(N)                         // split the T's into the desired N to make up the blocks
    .map(|chunk| {
            chunk.try_into().unwrap()
        })
    .collect();
    
    blocks
}

pub fn bytes_to_type<T>(input: Vec<u8>) -> Vec<T> 
    where T: Word 
{
    input
        .chunks_exact(size_of::<T>())       // convert the bytes into the desired T
        .map(T::from_le_bytes)                      // kinda unhapyp that I had to re-implement from_le_bytes in a custom trait, I wish I was able to restrict the where clause for T somehow to use the native from_le_bytes function of the unsigned ints (but als wouldn't work for u8)
        .collect()
}

pub fn type_to_bytes<T>(input: Vec<T>) -> Vec<u8> 
    where T: Word 
{
    input
		.iter()
		.flat_map(|n| n.to_le_bytes())
		.collect()
}

pub fn deblock<T, const N: usize>(input: Vec<[T; N]>) -> Vec<u8>
    where T: Word + Clone + TryFrom<usize>, T::Error: std::fmt::Debug, usize: TryFrom<T>
{   
    let mut data: Vec<u8> = Vec::new();

    for (i, block) in input.iter().enumerate() {
        let is_last = i == input.len() -1;
        
        let mut current_block: Vec<T> = block.to_vec();

        if is_last { current_block = depad(current_block); }        // if there were padding T's added to the last block, remove

        let mut current_block = type_to_bytes(current_block);
        /*
        let mut current_block: Vec<u8> = unsafe { // convert T to bytes
            slice::from_raw_parts(
                current_block.as_ptr().cast::<u8>(),
                current_block.len() * mem::size_of::<T>(),
            )}.to_vec();
        */
        if is_last && current_block.len() != 0 {                          // if it's the last T and there is some byte-level-padding, remove
            let byte_pad = current_block[current_block.len() -1] as usize;
            current_block = current_block[..current_block.len() - byte_pad].to_vec();
        }
        else if is_last { break; }                                        // If it's the last block, but it's full of padding, discard

        data.extend_from_slice(&current_block);
    }
    data
}

fn enpad<T>(mut input: Vec<T>, count: usize) -> Vec<T>
    where T: /*Word +*/ Clone + TryFrom<usize>, T::Error: std::fmt::Debug
{ 
    let pad = count - (input.len() % count);

    input.resize(input.len() + pad, T::try_from(pad).unwrap());

    input
}

fn depad<T>(input: Vec<T>) -> Vec<T>
    where T: Copy + Clone + TryFrom<usize>, T::Error: std::fmt::Debug, usize: TryFrom<T>
{
    let pad = usize::try_from(input[input.len() -1]).unwrap_or_default(); // I know this is unclean, this might fail silently

    let (output, _rest) = input.split_at(input.len() - pad);

    output.to_vec()
}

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

#[test]
fn padding_works() {
    let vector: Vec<u8> = [255; 5].to_vec();
    let padded = enpad(vector.clone(), 8);
    assert_eq!(padded, [255, 255, 255, 255, 255, 3, 3, 3]);
    let unpadded = depad(padded);
    assert_eq!(unpadded, vector);
}

#[test]
fn short_blocks_work() {
    let payload = "hello".as_bytes();
    let blocks = enblock::<u32, 4>(payload);
    let recovered = deblock(blocks);
    assert_eq!(payload.to_vec(), recovered);
}

#[test]
fn short_u8_blocks_work() {
    let payload = "hello".as_bytes();
    let blocks = enblock::<u8, 1>(payload);
    let recovered = deblock(blocks);
    assert_eq!(payload.to_vec(), recovered);
}

#[test]
fn short_u64_blocks_work() {
    let payload = "hello".as_bytes();
    let blocks = enblock::<u64, 6>(payload);
    let recovered = deblock(blocks);
    assert_eq!(payload.to_vec(), recovered);
}

#[test]
fn long_blocks_work() {
    let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
    let blocks = enblock::<u32, 4>(payload);
    let recovered = deblock(blocks);
    assert_eq!(payload.to_vec(), recovered);
}

#[test]
fn long_u8_blocks_work() {
    let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
    let blocks = enblock::<u8, 8>(payload);
    let recovered = deblock(blocks);
    assert_eq!(payload.to_vec(), recovered);
}
#[test]
fn long_u128_blocks_work() {
    let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
    let blocks = enblock::<u128, 100>(payload);
    let recovered = deblock(blocks);
    assert_eq!(payload.to_vec(), recovered);
}

#[test]
fn chacha_static() {
    let payload = "expand 32-byte k".as_bytes();
    let blocks = enblock::<u32, 4>(payload);
    let recovered = deblock(blocks);
    assert_eq!(payload.to_vec(), recovered);
}
