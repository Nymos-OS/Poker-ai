use gto_solver::holdem::Trainer;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = Trainer::load(&a[1]).unwrap();
    for k in &a[2..] { println!("{k}: {:?}", t.average(k).map(|v| v.iter().map(|x| (x*100.0).round()).collect::<Vec<_>>())); }
}
