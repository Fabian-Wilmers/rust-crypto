use crate::chunk_view::ChunkView;

/*
Can be
    Extendable-output function (XOF)
    Key derivation function (KDF)
    Pseudorandom function (PRF)
    Message authentication code (MAC)

*/

/// 256-bit constants to be used as initial chaining value when no key is applied, same as SHA3
const IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];
/// BLAKE3 permutation
const PERMUTATION: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8]; 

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

/// Test Doctest
/// ```
/// use rust_crypto::blake::hash;
/// use getrandom::fill;
/// 
/// let mut data: [u8;4096] = [0;4096];
/// getrandom::fill(&mut data[..]);
/// let hash = hash(&data);
/// assert!(hash.len() == 32);
/// ```
pub fn hash(input: &[u8]) -> [u8;32] {
    blake(input, &IV, 0).digest()
}

pub fn xof(input: &[u8], len: &u64) -> Vec<u8> {
    let mut res: Vec<u8> = Vec::with_capacity(*len as usize);
    let mut state = blake(input, &IV, 0);
    while res.len() < *len as usize {
        res.extend_from_slice(&state.output()[..(*len as usize - res.len()).min(64)]);
        state.ctr += 1;
    }
    res
}

/// Can be used as PRF or HMAC, in unlimited mode can be used as deterministig random bit generator DRBG
pub fn hash_keyed(input: &[u8], key: &[u32;8]) -> [u8;32] {
    blake(input, key, KEYED_HASH).digest()
}

/// Can be used as a KDF, with an additional context string to distinguish keys even with the same input
pub fn kdf(input: &[u8], context: &[u8]) -> [u8; 32] {
    let state = blake(context, &IV, DERIVE_KEY_CONTEXT);
    blake(input, &state.to_cv(), DERIVE_KEY_MATERIAL).digest()
}

fn blake(input: &[u8], key: &[u32;8], flags: u32) -> State {
    if input.is_empty() { return State {
        input_cv: *key,
        block: [0;16],
        ctr: 0,
        data_bytes: 0,
        flags: CHUNK_START | CHUNK_END | ROOT | flags
    };}

    let mut stack: Vec<State> = Vec::new();

    let mut tschunk_ctr: u64 = 0;
    for tschunk in ChunkView::<u8, 1024>::new(input).unexact() {
        let mut state = State {
            input_cv: *key,
            block: [0;16],
            ctr: tschunk_ctr,
            data_bytes: 64,
            flags: 0
        };

        let blocks = ChunkView::<u32, 16>::new(&tschunk);
        let blocks_len = blocks.zero_pad_with_len().len() - 1;
        let mut block_ctr = 0;
        for (block, padding) in blocks.zero_pad_with_len() {
            state.block = block.try_into().unwrap();
            state.flags = flags;

            if block_ctr == 0 { state.flags |= CHUNK_START }
            if block_ctr == blocks_len { 
                state.flags |= CHUNK_END;
                state.data_bytes = 64 - padding as u32;
                break
            }

            state.input_cv = state.to_cv();
            block_ctr += 1;
        }

        for _ in 0..tschunk_ctr.trailing_ones() {
            state = State::new_parent(
                &stack.pop().expect("Missing subtree").to_cv(), 
                &state.to_cv(), 
                &key, 
                &flags);
        };
        stack.push(state);  

        tschunk_ctr += 1; // Increment the counter for each computed 1024-byte chunk
    }

    let mut output = stack.pop().expect("Stack had 0 processed chunks");
    while let Some(left) = stack.pop() {
        output = State::new_parent(
            &left.to_cv(),
            &output.to_cv(),
            &key,
            &flags
        );
    }
    output.flags |= ROOT;
    output
}

struct State {
    input_cv: [u32; 8],
    block: [u32; 16],
    ctr: u64,
    data_bytes: u32,
    flags: u32
}

impl State {
    fn new_parent(left: &[u32;8], right: &[u32;8], key: &[u32;8], flags: &u32) -> Self {
        State {
        input_cv: *key,
        block: [
            left[0], left[1], left[2], left[3], left[4], left[5], left[6], left[7],
            right[0], right[1], right[2], right[3], right[4], right[5], right[6], right[7]
        ],
        ctr: 0,
        data_bytes: 64,
        flags: PARENT | flags
        }
    }

    fn to_array(&self) -> [u32; 16] {
        let mut state = [0u32; 16];             // Initialize local 16-word array v[0..15]
        state[0..8].copy_from_slice(&self.input_cv);   // First half key or IV, after that chaining value of the last iteration.
        state[8..12].copy_from_slice(&IV[0..4]); // Second half from IV.
        state[12] = self.ctr as u32; // Low word of the counter.
        state[13] = (self.ctr >> 32) as u32; // High word of the counter.
        state[14] = self.data_bytes; // 32-bit word encoding the number of application data bytes in the block, at least 0 and at most 64. That is, len is equal to 64 minus the number of padding bytes, which are set to zero (0x00).
        state[15] = self.flags; // Flags.
        
        state
    }

    fn compress(&self) -> [u32; 16] {
        let mut v = self.to_array();
        let mut m = self.block.clone();

        // 7 loops × 2 rounds/loop = 14 rounds
        for _round in 0..7 {
            blake_double_round(&mut v, &m);
            {
                let v = m.clone();
                for i in 0..m.len() {
                    m[i] = v[PERMUTATION[i]];
                }
            }
            // permute(&mut m);
        }
        for i in 0..v.len() / 2 {
            v[i] ^= v[i + 8];
            v[i + 8] ^= &self.input_cv[i];
        }
        v
    }

    fn to_cv(&self) -> [u32; 8] {
        self.compress()[..8].try_into().unwrap()
    }

    fn digest(&mut self) -> [u8; 32] {
        self.output()[..32].try_into().unwrap()
    }

    fn output(&mut self) -> [u8; 64] {
        let mut res= [0; 64];
        let words = self.compress();
        for i in  0..16 {
            res[i * 4..i * 4 + 4].copy_from_slice(&words[i].to_le_bytes());
        };
        res
    }
}

fn qr(v: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, x: u32, y: u32) {
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
    v[d] ^= v[a];
    v[d] = v[d].rotate_right(16);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] ^= v[c];
    v[b] = v[b].rotate_right(12);
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
    v[d] ^= v[a];
    v[d] = v[d].rotate_right(8);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] ^= v[c];
    v[b] = v[b].rotate_right(7);
}

fn blake_double_round(v: &mut [u32; 16], m: &[u32; 16]) {
    // TODO: Optimization, each round could be parallelized
    // Odd round
    qr(v, 0, 4, 8, 12, m[0], m[1]); // column 1
    qr(v, 1, 5, 9, 13, m[2], m[3]); // column 2
    qr(v, 2, 6, 10, 14, m[4], m[5]); // column 3
    qr(v, 3, 7, 11, 15, m[6], m[7]); // column 4
    // Even round
    qr(v, 0, 5, 10, 15, m[8], m[9]); // diagonal 1 (main diagonal)
    qr(v, 1, 6, 11, 12, m[10], m[11]); // diagonal 2
    qr(v, 2, 7, 8, 13, m[12], m[13]); // diagonal 3
    qr(v, 3, 4, 9, 14, m[14], m[15]); // diagonal 4
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_CONTEXT: &[u8] = "BLAKE3 2019-12-27 16:29:52 test vectors context".as_bytes();
    static _TEST_KEY: &[u8] = b"whats the Elvish word for friend";
    static TEST_KEY_WORDS: [u32;8] = [
        1952540791, 1752440947, 1816469605, 1752394102, 1919907616, 1868963940, 1919295602, 1684956521,
    ];

    // Paint the input with a repeating byte pattern. We use a cycle length of 251,
    // because that's the largest prime number less than 256. This makes it
    // unlikely to swapping any two adjacent input blocks or chunks will give the
    // same answer.
    fn paint_test_input(buf: &mut [u8]) {
        for (i, b) in buf.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
    }

    fn decode_hex(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let s = std::str::from_utf8(pair).unwrap();
                u8::from_str_radix(s, 16).unwrap()
            })
            .collect()
    }

    #[test]
    fn short_blake_works() {
        let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
        let hash = hash(payload);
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
        let hash = hash(payload.as_bytes());
        let print = hash
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect::<String>();
        println!("{:?}", print);
        //assert_eq!(payload, pt);
    }

    #[test]
    fn xof_works() {
        let len: u64 = 100;
        let hash = xof("blafabwfaf".as_bytes(), &len);
        assert_eq!(hash.len(), len as usize);
    }

    #[test]
    fn test_vector_0() {
        let mut input = vec![0; 0];
        paint_test_input(&mut input);
        assert_eq!(hash(&input), decode_hex("af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262e00f03e7b69af26b7faaf09fcd333050338ddfe085b8cc869ca98b206c08243a26f5487789e8f660afe6c99ef9e0c52b92e7393024a80459cf91f476f9ffdbda7001c22e159b402631f277ca96f2defdf1078282314e763699a31c5363165421cce14d")[..32]);
        assert_eq!(hash_keyed(&input, &TEST_KEY_WORDS), decode_hex("92b2b75604ed3c761f9d6f62392c8a9227ad0ea3f09573e783f1498a4ed60d26b18171a2f22a4b94822c701f107153dba24918c4bae4d2945c20ece13387627d3b73cbf97b797d5e59948c7ef788f54372df45e45e4293c7dc18c1d41144a9758be58960856be1eabbe22c2653190de560ca3b2ac4aa692a9210694254c371e851bc8f")[..32]);
        assert_eq!(kdf(&input, TEST_CONTEXT), decode_hex("2cc39783c223154fea8dfb7c1b1660f2ac2dcbd1c1de8277b0b0dd39b7e50d7d905630c8be290dfcf3e6842f13bddd573c098c3f17361f1f206b8cad9d088aa4a3f746752c6b0ce6a83b0da81d59649257cdf8eb3e9f7d4998e41021fac119deefb896224ac99f860011f73609e6e0e4540f93b273e56547dfd3aa1a035ba6689d89a0")[..32]);
    }

    #[test]
    fn test_vector_1() {
        let mut input = vec![0; 1];
        paint_test_input(&mut input);
        assert_eq!(hash(&input), decode_hex("2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213c3a6cb8bf623e20cdb535f8d1a5ffb86342d9c0b64aca3bce1d31f60adfa137b358ad4d79f97b47c3d5e79f179df87a3b9776ef8325f8329886ba42f07fb138bb502f4081cbcec3195c5871e6c23e2cc97d3c69a613eba131e5f1351f3f1da786545e5")[..32]);
        assert_eq!(hash_keyed(&input, &TEST_KEY_WORDS), decode_hex("6d7878dfff2f485635d39013278ae14f1454b8c0a3a2d34bc1ab38228a80c95b6568c0490609413006fbd428eb3fd14e7756d90f73a4725fad147f7bf70fd61c4e0cf7074885e92b0e3f125978b4154986d4fb202a3f331a3fb6cf349a3a70e49990f98fe4289761c8602c4e6ab1138d31d3b62218078b2f3ba9a88e1d08d0dd4cea11")[..32]);
        assert_eq!(kdf(&input, TEST_CONTEXT), decode_hex("b3e2e340a117a499c6cf2398a19ee0d29cca2bb7404c73063382693bf66cb06c5827b91bf889b6b97c5477f535361caefca0b5d8c4746441c57617111933158950670f9aa8a05d791daae10ac683cbef8faf897c84e6114a59d2173c3f417023a35d6983f2c7dfa57e7fc559ad751dbfb9ffab39c2ef8c4aafebc9ae973a64f0c76551")[..32]);
    }

    #[test]
    fn test_vector_65() {
        let mut input = vec![0; 65];
        paint_test_input(&mut input);
        assert_eq!(hash(&input), decode_hex("de1e5fa0be70df6d2be8fffd0e99ceaa8eb6e8c93a63f2d8d1c30ecb6b263dee0e16e0a4749d6811dd1d6d1265c29729b1b75a9ac346cf93f0e1d7296dfcfd4313b3a227faaaaf7757cc95b4e87a49be3b8a270a12020233509b1c3632b3485eef309d0abc4a4a696c9decc6e90454b53b000f456a3f10079072baaf7a981653221f2c")[..32]);
        assert_eq!(hash_keyed(&input, &TEST_KEY_WORDS), decode_hex("c0a4edefa2d2accb9277c371ac12fcdbb52988a86edc54f0716e1591b4326e72d5e795f46a596b02d3d4bfb43abad1e5d19211152722ec1f20fef2cd413e3c22f2fc5da3d73041275be6ede3517b3b9f0fc67ade5956a672b8b75d96cb43294b9041497de92637ed3f2439225e683910cb3ae923374449ca788fb0f9bea92731bc26ad")[..32]);
        assert_eq!(kdf(&input, TEST_CONTEXT), decode_hex("51fd05c3c1cfbc8ed67d139ad76f5cf8236cd2acd26627a30c104dfd9d3ff8a82b02e8bd36d8498a75ad8c8e9b15eb386970283d6dd42c8ae7911cc592887fdbe26a0a5f0bf821cd92986c60b2502c9be3f98a9c133a7e8045ea867e0828c7252e739321f7c2d65daee4468eb4429efae469a42763f1f94977435d10dccae3e3dce88d")[..32]);
    }

    #[test]
    fn test_vector_long() {
        let mut input = vec![0; 102400];
        paint_test_input(&mut input);
        assert_eq!(hash(&input), decode_hex("bc3e3d41a1146b069abffad3c0d44860cf664390afce4d9661f7902e7943e085e01c59dab908c04c3342b816941a26d69c2605ebee5ec5291cc55e15b76146e6745f0601156c3596cb75065a9c57f35585a52e1ac70f69131c23d611ce11ee4ab1ec2c009012d236648e77be9295dd0426f29b764d65de58eb7d01dd42248204f45f8e")[..32]);
        assert_eq!(hash_keyed(&input, &TEST_KEY_WORDS), decode_hex("1c35d1a5811083fd7119f5d5d1ba027b4d01c0c6c49fb6ff2cf75393ea5db4a7f9dbdd3e1d81dcbca3ba241bb18760f207710b751846faaeb9dff8262710999a59b2aa1aca298a032d94eacfadf1aa192418eb54808db23b56e34213266aa08499a16b354f018fc4967d05f8b9d2ad87a7278337be9693fc638a3bfdbe314574ee6fc4")[..32]);
        assert_eq!(kdf(&input, TEST_CONTEXT), decode_hex("4652cff7a3f385a6103b5c260fc1593e13c778dbe608efb092fe7ee69df6e9c6d83a3e041bc3a48df2879f4a0a3ed40e7c961c73eff740f3117a0504c2dff4786d44fb17f1549eb0ba585e40ec29bf7732f0b7e286ff8acddc4cb1e23b87ff5d824a986458dcc6a04ac83969b80637562953df51ed1a7e90a7926924d2763778be8560")[..32]);
    }
}