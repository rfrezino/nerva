use std::hint::black_box;
#[derive(Clone, Copy)]
struct Point { x: i64, y: i64 }
fn main() {
    let mut p = Point { x: 0, y: 0 };
    for n in 0..black_box(200000i64) { p = Point { x: p.x + n, y: p.y - n, ..p }; }
    println!("{} {}", p.x, p.y);
}
