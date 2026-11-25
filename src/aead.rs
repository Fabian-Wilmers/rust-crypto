use crate::chacha;
use crate::blake;

pub fn encrypt(plaintext: &mut [u8], key: [u32; 8], nonce: [u32; 3]) -> (&mut [u8], [u8; 32]) {
    let ct = chacha::encrypt(plaintext, key, nonce);
    let mac = blake::hash_keyed(ct, &key);
    (ct, mac)

}

pub fn decrypt(ciphertext: &mut [u8], key: [u32; 8], nonce: [u32; 3], mac: [u8; 32]) -> &mut [u8] {
    if blake::hash_keyed(ciphertext, &key) == mac {
        return chacha::decrypt(ciphertext, key, nonce)
    } else {
        panic!("MAC authentication failed!")
    }

}

#[test]
fn aead_works() {
    let data = String::from("hello world how are you doing today, I'm doing really fine")
        .as_bytes()
        .to_vec();
    let mut payload: &mut [u8] = &mut data.clone();
    let (ct, mac) = encrypt(&mut payload, [0; 8], [1 as u32, 2 as u32, 3 as u32]);
    let pt = decrypt(ct, [0; 8], [1 as u32, 2 as u32, 3 as u32], mac);
    assert_eq!(data, pt);
}