// use crate::blocking::{self, bytes_to_type, deblock, enblock};

const CONSTANT: [u32; 4] = [0x61707865, 0x3320646e, 0x79622d32, 0x6b206574]; // u32 encoded spec constant "expand 32-byte k"

// karo:
// - modify in place
// - no allocation
// - thiserror based error type (unlss no errors are ever thrown;i use thiserror/anyhow)
#[inline]
pub fn encrypt(plaintext: &mut [u8], key: [u32; 8], nonce: [u32; 3]) -> &mut [u8]/*Result<(), MyError>*/  {
    
	/*let blocks: Vec<Vec<u8>> = plaintext
        .chunks(64)
        .map(|chunk| chunk.try_into().unwrap())
        .collect();
    let mut ciphertext: Vec<u8> = Vec::new();
	*/
    let mut state: [u32; 16] = [0; 16];

    state[0..4].copy_from_slice(&CONSTANT);
    state[4..12].copy_from_slice(&key); // (256-bit = 8 words)
    state[12] = 1;
    state[13..16].copy_from_slice(&nonce); // (96-bit = 3 words)
	/*
    for pt_block in blocks.iter() {
        let keystream: [u32; 16] = chacha_block(&state);
        for (i, w) in keystream.iter().take(4).enumerate() {
            println!("{i}: {:08x}", w);
        }
        let keystream_block: Vec<u8> = keystream.iter().flat_map(|w| w.to_le_bytes()).collect();
        /*
        let keystream_block: [u8; 64] = unsafe {
            slice::from_raw_parts(
                keystream.as_ptr().cast::<u8>(),
                keystream.len() * mem::size_of::<u32>(),
            )}
            .try_into().unwrap();
        */
        let mut ct_block: Vec<u8> = pt_block
            .iter()
            .zip(keystream_block.iter())
            .map(|(&x1, &x2)| x1 ^ x2)
            .collect();
        ciphertext.append(&mut ct_block);

        state[12] += 1; // increment the counter
    }
    ciphertext
	*/
	for chunk in plaintext.chunks_mut(64) {
		let keystream: [u8; 64] = chacha_block(&state)
			.iter()
            .flat_map(|w| w.to_le_bytes())
            .collect::<Vec<u8>>()
            .try_into()
            .unwrap();
        /* 
        chunk
            .iter()
            .zip(keystream.iter())
            .map(|(&x1, &x2)| x1 ^ x2)
            .collect();
        */
        for (b, &k) in chunk.iter_mut().zip(&keystream) {
            *b ^= k;
        }

        state[12] = state[12].wrapping_add(1); 
	}
	plaintext
}

pub fn decrypt(ciphertext: &mut [u8], key: [u32; 8], nonce: [u32; 3]) -> &mut [u8] {
    encrypt(ciphertext, key, nonce)
}

pub fn block_encrypt(plaintext: Vec<[u32; 16]>, key: [u32; 8], nonce: [u32; 3]) -> Vec<[u32; 16]> {
    let mut ciphertext: Vec<[u32; 16]> = Vec::new();

    let mut state: [u32; 16] = [0; 16];

    state[0..4].copy_from_slice(&CONSTANT);
    state[4..12].copy_from_slice(&key); // (256-bit = 8 words)
    state[12] = 1;
    state[13..16].copy_from_slice(&nonce); // (96-bit = 3 words)

    for pt_block in plaintext {
        let keystream: [u32; 16] = chacha_block(&state);
        let mut ct_block: [u32; 16] = [0; 16];

        for i in 0..pt_block.len() {
            ct_block[i] = pt_block[i] ^ keystream[i]
        }
        ciphertext.push(ct_block);
        state[12] += 1; // increment the counter
    }
    ciphertext
}

pub fn block_decrypt(ciphertext: Vec<[u32; 16]>, key: [u32; 8], nonce: [u32; 3]) -> Vec<[u32; 16]> {
    block_encrypt(ciphertext, key, nonce)
}

fn qr(v: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, x: u32, y: u32) {
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
    v[d] ^= v[a];
    v[d] = v[d].rotate_left(16);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] ^= v[c];
    v[b] = v[b].rotate_left(12);
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
    v[d] ^= v[a];
    v[d] = v[d].rotate_left(8);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] ^= v[c];
    v[b] = v[b].rotate_left(7);
}

pub fn chacha_double_round(v: &mut [u32; 16], m: &[u32; 16]) {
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

fn chacha_block(state: &[u32; 16]) -> [u32; 16] {
    let mut v: [u32; 16] = state.clone();
    let m: [u32; 16] = [0u32; 16]; // This is just so code can be re-used for BLAKE3 

    // 10 loops × 2 rounds/loop = 20 rounds
    for _i in 0..10 {
        chacha_double_round(&mut v, &m);
    }
    for i in 0..state.len() {
        v[i] = v[i].wrapping_add(state[i]);
    }
    v
}

#[test]
fn long_chacha_works() {
    let data = String::from("hello world how are you doing today, I'm doing really fine")
        .as_bytes()
        .to_vec();
    let mut payload: &mut [u8] = &mut data.clone();
    //let blocks = blocking::enblock::<u32, 16>(payload);
    let ct = encrypt(&mut payload, [0; 8], [1 as u32, 2 as u32, 3 as u32]);
    let pt = decrypt(ct, [0; 8], [1 as u32, 2 as u32, 3 as u32]);
    //let recovered = blocking::deblock(pt);
    assert_eq!(data, pt);
}

#[test]
fn rfc8439_test_quarter_round() {
    let mut state = [
        0x11111111, 0x01020304, 0x9b8d6f43, 0x01234567, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    qr(&mut state, 0, 1, 2, 3, 0, 0);

    assert_eq!(state[0], 0xea2a92f4);
    assert_eq!(state[1], 0xcb1cf8ce);
    assert_eq!(state[2], 0x4581472e);
    assert_eq!(state[3], 0x5881c4bb);
}

#[test]
fn rfc8439_block_function() {
    let state: [u32; 16] = [
        0x61707865, 0x3320646e, 0x79622d32, 0x6b206574, 0x03020100, 0x07060504, 0x0b0a0908,
        0x0f0e0d0c, 0x13121110, 0x17161514, 0x1b1a1918, 0x1f1e1d1c, 0x00000001, 0x09000000,
        0x4a000000, 0x00000000,
    ];
    let result = chacha_block(&state);
    let rfc_result: [u32; 16] = [
        0xe4e7f110, 0x15593bd1, 0x1fdd0f50, 0xc47120a3, 0xc7f4d1c7, 0x0368c033, 0x9aaa2204,
        0x4e6cd4c3, 0x466482d2, 0x09aa9f07, 0x05d7c214, 0xa2028bd9, 0xd19c12b5, 0xb94e16de,
        0xe883d0cb, 0x4e3c50a2,
    ];
    assert_eq!(result, rfc_result)
}


// #[test]
// fn rfc8439_chacha_cipher() {
//     let rfc_key: [u32; 8] = blocking::bytes_to_type(
//         [
//             0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
//             0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
//             0x1c, 0x1d, 0x1e, 0x1f,
//         ]
//         .to_vec(),
//     )
//     .try_into()
//     .unwrap();
//     let rfc_nonce: [u32; 3] = blocking::bytes_to_type(
//         [
//             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x00,
//         ]
//         .to_vec(),
//     )
//     .try_into()
//     .unwrap();
//     let mut rfc_pt: Vec<u8> = "Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.".as_bytes().to_vec();
//     let mut rfc_pt: &mut [u8] = &mut rfc_pt;
//     //let blocks = rfc_pt.chunks_exact(16).map(|chunk| { chunk.try_into().unwrap() }).collect();
//     let ct = encrypt(&mut rfc_pt, rfc_key, rfc_nonce);
//     //ct.push([16; 16]);
//     //let result = deblock(ct);
//     let rfc_result: Vec<u8>/*: [u8; 114]*/ = [
//     0x6e, 0x2e, 0x35, 0x9a, 0x25, 0x68, 0xf9, 0x80,
//     0x41, 0xba, 0x07, 0x28, 0xdd, 0x0d, 0x69, 0x81,
//     0xe9, 0x7e, 0x7a, 0xec, 0x1d, 0x43, 0x60, 0xc2,
//     0x0a, 0x27, 0xaf, 0xcc, 0xfd, 0x9f, 0xae, 0x0b,
//     0xf9, 0x1b, 0x65, 0xc5, 0x52, 0x47, 0x33, 0xab,
//     0x8f, 0x59, 0x3d, 0xab, 0xcd, 0x62, 0xb3, 0x57,
//     0x16, 0x39, 0xd6, 0x24, 0xe6, 0x51, 0x52, 0xab,
//     0x8f, 0x53, 0x0c, 0x35, 0x9f, 0x08, 0x61, 0xd8,
//     0x07, 0xca, 0x0d, 0xbf, 0x50, 0x0d, 0x6a, 0x61,
//     0x56, 0xa3, 0x8e, 0x08, 0x8a, 0x22, 0xb6, 0x5e,
//     0x52, 0xbc, 0x51, 0x4d, 0x16, 0xcc, 0xf8, 0x06,
//     0x81, 0x8c, 0xe9, 0x1a, 0xb7, 0x79, 0x37, 0x36,
//     0x5a, 0xf9, 0x0b, 0xbf, 0x74, 0xa3, 0x5b, 0xe6,
//     0xb4, 0x0b, 0x8e, 0xed, 0xf2, 0x78, 0x5e, 0x42,
//     0x87, 0x4d].to_vec();
//     //let rfc_result = enblock::<u32, 16>(&rfc_result);
//     assert_eq!(ct, rfc_result)
// }
