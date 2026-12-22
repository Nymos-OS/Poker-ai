use gto_solver::holdem::{equity_and_strength, Rng, Trainer};
use std::time::Instant;
fn main() {
    let mut rng = Rng::new(1);
    let t = Instant::now();
    let mut acc = 0.0;
    for i in 0..2000u32 {
        let h = [(i % 52) as u8, ((i * 7 + 3) % 52) as u8];
        if h[0] == h[1] || h.iter().any(|c| [10u8, 20, 30].contains(c)) { continue; }
        let mut b = vec![];
        for c in [10u8, 20, 30] { if !h.contains(&c) { b.push(c); } }
        acc += equity_and_strength(h, &b, 100, &mut rng).0;
    }
    eprintln!("버킷 1회(100샘플): {:.1}µs ({acc:.0})", t.elapsed().as_secs_f64() * 1e6 / 2000.0);
    let tr = Trainer::new(400, 100, 2);
    let t = Instant::now();
    tr.train(20000, 5);
    eprintln!("1스레드 학습: {:.0}회/초, 상황 {}개", 20000.0 / t.elapsed().as_secs_f64(), tr.len());
}
