use getrandom;
use primitive_types::U256;

pub fn get_random_u256() -> Result<U256, getrandom::Error> {
    let mut buf = [0u8; 32];
    getrandom::fill(&mut buf)?;
    Ok(U256::from_big_endian(&buf))
}

pub fn get_random_u128() -> Result<u128, getrandom::Error> {
    let mut buf = [0u8; 16];
    getrandom::fill(&mut buf)?;
    Ok(u128::from_ne_bytes(buf))
}

pub fn to_u32_blocks_256(input: impl Into<Vec<u8>>) -> Vec<[u32; 8]> {
    let bytes = input.into();

    let mut result: Vec<[u32; 8]> = Vec::new();

    // process in chunks of 32 bytes (256 bits)
    for chunk in bytes.chunks(32) {

        let mut block = [0u32; 8];

        for (i, word) in chunk.chunks(4).enumerate() {
            let mut arr = [0u8; 4];

            // copy up to 4 bytes into the 32-bit buffer
            for (j, b) in word.iter().enumerate() {
                arr[j] = *b;
            }

            // interpret as big-endian u32
            block[i] = u32::from_be_bytes(arr);
        }

        result.push(block);
    }

    result
}