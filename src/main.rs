mod chacha;
mod blake;
mod helpers;
mod blocking;
mod binary_search;
fn main() {
    let key = blocking::enblock::<u32, 8>("4c!#s}hyANjbj;;BS!9ly2_E_:/y]8W[".as_bytes())[0];
    let nonce = [52353423 as u32, 34256723 as u32, 8325321 as u32];
    let mut data = String::from("Hello world how are you doing today, I'm doing really fine. It's a quite beautiful day, a bit too hot for my liking, but what can you do, it is what it is.");
    let mut data= data.as_bytes().to_vec();
    let mut data: &mut [u8] = &mut data;
    //let blocks = blocking::enblock::<u32, 16>(data);
    let ct = chacha::encrypt(data, key, nonce);
    println!("CT = {:?}", ct);
    let pt = chacha::decrypt(ct, key, nonce);
    //let deblock = blocking::deblock(pt);
    println!("PT = {:?}", str::from_utf8(pt));
}