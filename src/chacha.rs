use crate::blocking::{self, bytes_to_type, deblock, enblock};

const CONSTANT: [u32; 4] = [268373168, 32760, 2027654286, 3151743597]; // u32 encoded spec constant "expand 32-byte k"

pub fn encrypt(plaintext: Vec<[u32; 16]>, key: [u32; 8], nonce: [u32; 3]) -> Vec<[u32; 16]>{
	let mut ciphertext: Vec<[u32; 16]> = Vec::new();
	
	let mut state: [u32; 16] = [0; 16];

	state[0..4].copy_from_slice(&CONSTANT);
	state[4..12].copy_from_slice(&key); // (256-bit = 8 words)
	state[12] = 1;
	state[13..16].copy_from_slice(&nonce);  // (96-bit = 3 words)
	
	for pt_block in plaintext {
		let keystream: [u32; 16] = chacha_block(&state);
		let mut ct_block: [u32; 16] = [0; 16];

		for i in 0..pt_block.len() {
			ct_block[i] = pt_block[i] ^ keystream[i]
		}
		ciphertext.push(ct_block);
		state[12] += 1; 											// increment the counter
	}
	ciphertext
}

pub fn decrypt(ciphertext: Vec<[u32; 16]>, key: [u32; 8], nonce: [u32; 3]) -> Vec<[u32; 16]>{ encrypt(ciphertext, key, nonce) }

fn QR(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    x[a] = x[a].wrapping_add(x[b]); x[d] ^= x[a]; x[d] = x[d].rotate_left(16);
    x[c] = x[c].wrapping_add(x[d]); x[b] ^= x[c]; x[b] = x[b].rotate_left(12);
    x[a] = x[a].wrapping_add(x[b]); x[d] ^= x[a]; x[d] = x[d].rotate_left(8);
    x[c] = x[c].wrapping_add(x[d]); x[b] ^= x[c]; x[b] = x[b].rotate_left(7);
}

fn chacha_block(block: &[u32; 16]) -> [u32; 16] {
	let mut x: [u32; 16] = [0u32; 16];
	let rounds = 10;

	for i in 0..16 {
		x[i] = block[i].clone();
	}
	// 10 loops × 2 rounds/loop = 20 rounds
	for _i in 0..rounds {
		// Odd round
		QR(&mut x, 0, 4, 8, 12); // column 1
		QR(&mut x, 1, 5, 9, 13); // column 2
		QR(&mut x, 2, 6, 10, 14); // column 3
		QR(&mut x, 3, 7, 11, 15);// column 4
		// Even round
		QR(&mut x, 0, 5, 10, 15);// diagonal 1 (main diagonal)
		QR(&mut x, 1, 6, 11, 12); // diagonal 2
		QR(&mut x, 2, 7, 8, 13);// diagonal 3
		QR(&mut x, 3, 4, 9, 14);// diagonal 4
	}
	for i in 0..16 { 
		x[i] = x[i].wrapping_add(block[i]);
	}
	x
}

#[test]
fn long_chacha_works() {
    let payload = "hello world how are you doing today, I'm doing really fine".as_bytes();
    let blocks = blocking::enblock::<u32, 16>(payload);
	let ct = encrypt(blocks, [0; 8],[1 as u32, 2 as u32, 3 as u32]);
	let pt = decrypt(ct, [0; 8],[1 as u32, 2 as u32, 3 as u32]);
    let recovered = blocking::deblock(pt);
    assert_eq!(payload.to_vec(), recovered);
}

#[test]
fn rfc8439_test_quarter_round() {
    let mut state = [
        0x11111111,
        0x01020304,
        0x9b8d6f43,
        0x01234567,
        0,0,0,0,0,0,0,0,0,0,0,0,
    ];

    QR(&mut state, 0, 1, 2, 3);

    assert_eq!(state[0], 0xea2a92f4);
    assert_eq!(state[1], 0xcb1cf8ce);
    assert_eq!(state[2], 0x4581472e);
    assert_eq!(state[3], 0x5881c4bb);
}

#[test]
fn rfc8439_block_function() {
	let state: [u32; 16] = [
		0x61707865,  0x3320646e,  0x79622d32,  0x6b206574,
		0x03020100,  0x07060504,  0x0b0a0908,  0x0f0e0d0c,
		0x13121110,  0x17161514,  0x1b1a1918,  0x1f1e1d1c,
		0x00000001,  0x09000000,  0x4a000000,  0x00000000
	];
	let result = chacha_block(&state);
	let rfc_result: [u32; 16] = [
		0xe4e7f110,  0x15593bd1,  0x1fdd0f50,  0xc47120a3,
		0xc7f4d1c7,  0x0368c033,  0x9aaa2204,  0x4e6cd4c3,
		0x466482d2,  0x09aa9f07,  0x05d7c214,  0xa2028bd9,
		0xd19c12b5,  0xb94e16de,  0xe883d0cb,  0x4e3c50a2
	];
	assert_eq!(result, rfc_result)
}

#[test]
fn rfc8439_chacha_cipher() {
	let rfc_key: [u32; 8] = blocking::bytes_to_type([
			0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f
		].to_vec()).try_into().unwrap();
	let rfc_nonce: [u32; 3] = blocking::bytes_to_type([
			00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x00
		].to_vec()).try_into().unwrap();
	let rfc_pt: Vec<u32> = bytes_to_type("Ladies and Gentlemen of the class of '99: If I could offer you only one tip forthe future, sunscreen would be it.".as_bytes().to_vec());
	let blocks = rfc_pt.chunks_exact(16).map(|chunk| { chunk.try_into().unwrap() }).collect();
	let mut ct = encrypt(blocks, rfc_key, rfc_nonce);
	ct.push([16; 16]);
	let result = deblock(ct);
	let rfc_result: [u8; 114] = [
    0x6e, 0x2e, 0x35, 0x9a, 0x25, 0x68, 0xf9, 0x80,
    0x41, 0xba, 0x07, 0x28, 0xdd, 0x0d, 0x69, 0x81,
    0xe9, 0x7e, 0x7a, 0xec, 0x1d, 0x43, 0x60, 0xc2,
    0x0a, 0x27, 0xaf, 0xcc, 0xfd, 0x9f, 0xae, 0x0b,
    0xf9, 0x1b, 0x65, 0xc5, 0x52, 0x47, 0x33, 0xab,
    0x8f, 0x59, 0x3d, 0xab, 0xcd, 0x62, 0xb3, 0x57,
    0x16, 0x39, 0xd6, 0x24, 0xe6, 0x51, 0x52, 0xab,
    0x8f, 0x53, 0x0c, 0x35, 0x9f, 0x08, 0x61, 0xd8,
    0x07, 0xca, 0x0d, 0xbf, 0x50, 0x0d, 0x6a, 0x61,
    0x56, 0xa3, 0x8e, 0x08, 0x8a, 0x22, 0xb6, 0x5e,
    0x52, 0xbc, 0x51, 0x4d, 0x16, 0xcc, 0xf8, 0x06,
    0x81, 0x8c, 0xe9, 0x1a, 0xb7, 0x79, 0x37, 0x36,
    0x5a, 0xf9, 0x0b, 0xbf, 0x74, 0xa3, 0x5b, 0xe6,
    0xb4, 0x0b, 0x8e, 0xed, 0xf2, 0x78, 0x5e, 0x42,
    0x87, 0x4d];
	//let rfc_result = enblock::<u32, 16>(&rfc_result);
	assert_eq!(result, rfc_result.to_vec())
}