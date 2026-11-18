use std::collections::btree_map::Range;
use std::ops::RangeFrom;

use crate::blocking::{bytes_to_type, type_to_bytes}; use crate::chunk_view::Chunk;
// , deblock, enblock};
use crate::{chacha::chacha_double_round, chunk_view::ChunkView};

/*
Can be
    Extendable-output function (XOF)
    Key derivation function (KDF)
    Pseudorandom function (PRF)
    Message authentication code (MAC)

*/

// 256-bit constants to be used as initial chaining value when no key is applied, same as SHA3
const IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];
const PERMUTATION: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8]; // BLAKE3 permutation

/// This flag must set for the first block of each chunk, and only for this block.
const CHUNK_START: u32 = 0x01; 
/// This flag signals the end of the chunk. It must be set for the compression function of the last block within a chunk, and only for this block. If a chunk contains only one block, that block must set both CHUNK_START and CHUNK_END.
const CHUNK_END: u32 = 0x02; 
/// In the binary tree structure, this flag must be set on parent nodes (non-chunk nodes), and only for parent nodes. It signals that the node combines the 32-byte outputs of nodes in the tree (chunks of parents). A parent node always processes exactly 64 bytes, that is, the concatenation of two 32-byte output values from a child node.
const PARENT: u32 = 0x04; 
/// This flag must be set to the final compression in the tree, representing the root, and only for such nodes. The root node may be a parent node, but may also be the last compression of a chunk processing leaf (if there is a single chunk). In this latter case, only the last compression function sets the ROOT flag. In the case of a parent node, there is a single compression function, which sets the ROOT flag.
const ROOT: u32 = 0x08; 
/// This flag must be set to all compression functions when using BLAKE3 in the keyed_hash mode, and only in this mode. In this mode, a 256-bit key must be used as initial chaining value instead of IV.
const KEYED_HASH: u32 = 0x10; 
/// These flags are used in BLAKE3's derive_key mode, where the context string is first hashed by a (non-keyed) BLAKE3 instance must set the DERIVE_KEY_CONTEXT to all compression functions; the 32-byte output is then used as the key of a keyed BLAKE3 instance hashing the key material, which must set DERIVE_KEY_MATERIAL (but not DERIVE_KEY_CONTEXT) to all compression functions.
const DERIVE_KEY_CONTEXT: u32 = 0x20; 
/// These flags are used in BLAKE3's derive_key mode, where the context string is first hashed by a (non-keyed) BLAKE3 instance must set the DERIVE_KEY_CONTEXT to all compression functions; the 32-byte output is then used as the key of a keyed BLAKE3 instance hashing the key material, which must set DERIVE_KEY_MATERIAL (but not DERIVE_KEY_CONTEXT) to all compression functions.
const DERIVE_KEY_MATERIAL: u32 = 0x40; 

// const SIGMA: [[usize; 16]; 10] = [
//     [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
//     [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
//     [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
//     [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
//     [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
//     [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
//     [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
//     [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
//     [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
//     [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
// ];

/// Test Doctest
/// ```
/// use rust_crypto::blake::blake;
/// use getrandom::fill;
/// 
/// let mut data: [u8;4096] = [0;4096];
/// getrandom::fill(&mut data[..]);
/// let hash = blake(&data);
/// assert!(hash.len() == 32);
/// ```
pub fn blake(input: &[u8]) -> [u8;32] {
    blake_keyed(input, None)
}


/// Can be used as PRF or HMAC, in unlimited mode can be used as deterministig random bit generator DRBG
pub fn blake_keyed(input: &[u8], key: Option<[u32;8]>) -> [u8;32] {

    let key = key.or(Some(IV)).unwrap();

    let mut stack: Vec<[u32;8]> = Vec::new(); 
    let mut chunk_ctr: u64 = 0;

    for chunk in ChunkView::<u8, 1024>::new(input).unexact() {

        //  p[0] = 0x0101kknn     p[1..7] = 0  // where kk is length of key in bytes, and nn is length of hash in byte. kk = 0 is unkeyed hashing

        let mut state = [0u32; 16];
        // Initialize local 16-word array v[0..15]
        state[0..8].copy_from_slice(&key[0..8]); // First half key or IV, after that chaining value of the last iteration.
        state[8..12].copy_from_slice(&IV[0..4]); // Second half from IV.
        state[12] = chunk_ctr as u32; // Low word of the counter.
        state[13] = (chunk_ctr >> 32) as u32; // High word of the counter.
        state[14] = 0; // 32-bit word encoding the number of application data bytes in the block, at least 1 and at most 64. That is, len is equal to 64 minus the number of padding bytes, which are set to zero (0x00).
        state[15] = 0; // Flags.


        //     let mut cv  = chunk_hash(chunk);

        //     While the least-significant bit is 0, so there is an even numer of nodes in the stack (shouldn't it be uneven?), take the last and perform operations with it
        //     while stack.len() % 2 == 0 {
        //         let left = stack.pop().unwrap();
        //         cv = parent_hash(left, cv);
        //         count >>= 1;
        //     }

        //     stack.push(cv);
        // }

        for (block, padding) in ChunkView::<u32, 16>::new(&chunk).zero_pad_with_len() {
            state[14] = 64 - padding as u32;
            let compressed = blake_compress(&state, &mut block.try_into().unwrap());
            state[0..8].copy_from_slice(&compressed);
        }

        let i: usize = chunk_ctr.trailing_ones().try_into().unwrap();
        match i {
            0 => stack.push(state[0..8].try_into().unwrap()),
            1..64 => {
                parent_merge(&mut stack, &state[0..8].try_into().unwrap(), i, &key);
            },
            _ => panic!("chunk_ctr had more than 64 traling ones on a u64")
        }
        chunk_ctr += 1; // Increment the counter for each new 1024-byte chunk
    }

    // Implementation using the old chunk_view
	// let chunks = ChunkView::new(input, 1024);
	// for chunk in chunks.into_iter() {
	// 	let blocks = ChunkView::new(chunk, 64);
	// 	for block in blocks.into_iter() {
	// 		let mut block: [u32;16] = bytes_to_type::<u32>(block.to_vec()).try_into().unwrap();
	// 		let compressed = blake_compress(&state, &mut block);
	// 		state[0..8].copy_from_slice(&compressed);
    //     	state[13] += 1; // Increment the counter for each new 1024-byte chunkchunk
	// 	}
	// }

    // Implementation using manual chunking
    // let chunks: Vec<[u8; 1024]> = input
    //     .chunks(1024) // Split into 1024-byte chunks
    //     .map(|chunk| chunk.try_into().unwrap())
    //     .collect();
	// let foo = input.chunks_exact(1024).collect();

    // for mut chunk in chunks {
    //     if chunk.len() % 64 != 0 {
    //         state[14] = chunk.len() as u32;
	// 		let tmp = chunk;
    //         chunk = [0u8; 64];
    //         chunk[..tmp.len()]
    //             .copy_from_slice(&tmp);
	// 		let chunk: [u32;16] = chunk.try_into().unwrap();
            /*let mod_val = chunk.len() % 64;
            let new_len = chunk.len() + 64 - mod_val;
            chunk.resize(new_len, 0); */
        // }
        // let mut blocks = blocking::enblock::<u32, 16>(&chunk);
        // for mut block in blocks {
        //     let compressed = blake_compress(&state, &mut block);
        //     state[0..8].copy_from_slice(&compressed[0..8]);
        // }

        // state[0..8].copy_from_slice(&blake_compress(&state, &mut chunk));
        // state[13] += 1; // Increment the counter for each new 1024-byte chunk
    // }
	let r: [u8;32] = [0u8;32]; // type_to_bytes(state[..8].to_vec()).try_into().expect("r did not manage to try_into");
	r
}

pub fn blake_kdf() -> [u8; 32] {
    // Can be used as KDF
    unimplemented!("KDF, idfk, maybe some day");
}

fn parent_merge(stack: &mut Vec<[u32;8]>, block: &[u32;8], i: usize, key: &[u32;8]) -> () {
    let mut state: [u32; 16] = [0u32;16]; // Initialize local 16-word array state[0..15]
    state[0..8].copy_from_slice(&key[0..8]); // First half key or IV, after that chaining value of the last iteration.
    state[8..12].copy_from_slice(&IV[0..4]); // Second half from IV.
    state[12] = 0; // Low word of the counter.
    state[13] = 0; // High word of the counter.
    state[14] = 64; // 32-bit word encoding the number of application data bytes in the block, at least 1 and at most 64. That is, len is equal to 64 minus the number of padding bytes, which are set to zero (0x00).
    state[15] = 0; // Flags.
    
    let mut cv: [u32; 16] = [0u32;16];
    cv[0..8].copy_from_slice(block);

    for i in 0..i{
        cv[8..16].copy_from_slice(&stack[i]);
        let compressed = blake_compress(&state, &mut cv);
        cv[0..8].copy_from_slice(&compressed);
    };
    stack.push(cv[0..8].try_into().unwrap());
}

fn blake_compress(state: &[u32; 16], m: &mut [u32; 16]) -> [u32; 8] {
    let mut v: [u32; 16] = state.clone();

    // 7 loops × 2 rounds/loop = 14 rounds
    for _round in 0..6 {
        // let sigma = &SIGMA[round];
        // let p = std::array::from_fn(|i| block[sigma[i]]);
        chacha_double_round(&mut v, &m);
        permute(m);
    }
    for i in 0..v.len() / 2 {
        v[i] ^= v[i + 8];
        v[i + 8] ^= state[i];
    }
    v[..8].try_into().unwrap()
}

fn permute(m: &mut [u32; 16]) -> () {
    let v = m.clone();
    for i in 0..m.len() {
        m[i] = v[PERMUTATION[i]];
    }
}

#[test]
fn short_blake_works() {
    let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
    let hash = blake(payload);
    let hash = hash
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>();
    println!("{:?}", hash);
    //assert_eq!(payload, pt);
}

#[test]
fn long_blake_works() {
    let payload = "BLAKE3's chunk processing divides the BLAKE3 input into 1024-byte chunks, which will be leaves of a binary tree. The last chunk will be of less than 1024 bytes if the message byte length is not a multiple of 1024. Chunks are divided into 64-byte blocks. The last block of the last chunk may be shorter, but not empty, unless the entire input is empty. If necessary, the last block is padded with zeros to be 64-byte. Each chunk is processed by iterating the compression function (1024/64 = 16 times for a full 1024-byte chunk) to process 64-byte blocks, each parsed as 16 32-bit little-endian words. The output of each compression function is h[0..7], the 8-word truncated output, which is the input of the next compression function (and the output of the chunk processing for the last compression function call). Compression function input arguments are set as follows:

h[0..7]
    For the first block of a chunk, this is set either to the key, or to the IV if no key is defined. For subsequent block, h is set to the output of the previous block's compression.

m[0..15]
    This is the block processed by the compression function.
t[0..1]
    The counter t for each block is the chunk index, that is, 0 for all blocks in the first chunk, 1 for all blocks in the second chunk, and so on.
len
    The block length is set to 64 for all blocks except the last block of a chunk, where it is the number of data bytes (thus excluding padding zeros.)
flag
    The first block of each chunk sets the CHUNK_START flag (cf. Table 3), and the last block of each chunk sets the CHUNK_END flag. If a chunk contains only one block, that block sets both CHUNK_START and CHUNK_END. If a chunk is the root of its tree, the last block of that chunk also sets the ROOT flag. Multiple flags may thus be set.

Flags are set as specified in Section 2.5. More than one flag may be set, for example the first compression of the first chunk will have CHUNK_START and KEYED_HASH set. If a chunk is only 64-byte, then its only compression will in addition have the CHUNK_END flag set.";
    let hash = blake(payload.as_bytes());
    let hash = hash
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>();
    println!("{:?}", hash);
    //assert_eq!(payload, pt);
}