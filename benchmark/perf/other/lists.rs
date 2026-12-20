use std::hint::black_box;
fn main() {
    let s: i64 = (0..black_box(200000i64)).map(|n| n * n).filter(|n| n & 1 == 0).sum();
    println!("{}", s);
}
