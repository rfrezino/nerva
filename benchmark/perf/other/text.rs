use std::hint::black_box;
fn main() {
    let mut acc = String::new();
    for n in 0..black_box(20000) { acc = acc + &n.to_string() + ","; }
    println!("{}", acc.len());
}
