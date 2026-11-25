use rust_crypto::chunk_view::ChunkView;
use rust_crypto::chacha;

fn main() {
    let key = ChunkView::<u32, 8>::new("4c!#s}hyANjbj;;BS!9ly2_E_:/y]8W[".as_bytes()).get(0).unwrap().to_array::<8>().unwrap();
    let nonce = [52353423 as u32, 34256723 as u32, 8325321 as u32];
    let input = "Hello world how are you doing today, I'm doing really fine. It's a quite beautiful day, a bit too hot for my liking, but what can you do, it is what it is.";
    println!("Input = {:?}", input);
    let mut pt = input.as_bytes().to_owned();
    let ct = chacha::encrypt(&mut pt, key, nonce);
    println!("CT = {:?}", ct);
    let pt = chacha::decrypt(ct, key, nonce);
    println!("PT = {:?}", str::from_utf8(pt).unwrap());
}
