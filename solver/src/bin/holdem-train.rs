//! 홀덤 AI 학습 (Rust, 멀티코어).
//!
//! holdem-train --iterations 1000000 --model models/bot.json.gz [--threads 8] [--fresh]
use gto_solver::holdem::Trainer;
use std::sync::atomic::Ordering;
use std::time::Instant;

fn arg(args: &[String], names: &[&str]) -> Option<String> {
    args.iter().position(|a| names.contains(&a.as_str())).and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("사용법: holdem-train [-n 반복수] [-m 모델경로] [--threads N] [--save-every N] [--fresh] [--abstraction 1|2] [--stack 칩 (블라인드 1/2 기준, 기본 200 = 100BB)]");
        return;
    }
    let iters: u64 = arg(&args, &["-n", "--iterations"]).and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let model = arg(&args, &["-m", "--model"]).unwrap_or_else(|| "models/bot.json.gz".into());
    let threads: usize = arg(&args, &["--threads"]).and_then(|v| v.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4));
    let save_every: u64 = arg(&args, &["--save-every"]).and_then(|v| v.parse().ok()).unwrap_or(500_000);
    let fresh = args.iter().any(|a| a == "--fresh");
    // 새 모델의 상황 구분 버전 (기본 1, 2는 더 많은 학습 필요). 기존 모델을 이어서 학습할 땐 파일에 적힌 버전을 따른다
    let abstraction: u32 = arg(&args, &["--abstraction"]).and_then(|v| v.parse().ok()).unwrap_or(1);
    let samples: usize = arg(&args, &["--equity-samples"]).and_then(|v| v.parse().ok())
        .unwrap_or(if abstraction >= 2 { 100 } else { 60 });

    let stack: i32 = arg(&args, &["--stack"]).and_then(|v| v.parse().ok()).unwrap_or(gto_solver::holdem::DEFAULT_STACK);
    let trainer = if std::path::Path::new(&model).exists() && !fresh {
        let t = Trainer::load(&model).expect("모델 불러오기 실패");
        eprintln!("기존 모델 불러옴: {model} (누적 {}회, 상황 {}개)", t.iterations.load(Ordering::Relaxed), t.len());
        t
    } else {
        eprintln!("새 모델로 학습 시작 ({threads}스레드, 상황 구분 v{abstraction}, 승률 샘플 {samples}, 스택 {stack}칩)");
        Trainer::new(stack, samples, abstraction)
    };

    let start = trainer.iterations.load(Ordering::Relaxed);
    let target = start + iters;
    let t0 = Instant::now();
    let chunk = 20_000u64;
    let mut seed = t0.elapsed().as_nanos() as u64 ^ std::process::id() as u64;
    let mut last_save = start;
    while trainer.iterations.load(Ordering::Relaxed) < target {
        let left = target - trainer.iterations.load(Ordering::Relaxed);
        let per = (chunk.min(left) / threads as u64).max(1);
        std::thread::scope(|s| {
            for _ in 0..threads {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let sd = seed;
                let tr = &trainer;
                s.spawn(move || tr.train(per, sd));
            }
        });
        let done = trainer.iterations.load(Ordering::Relaxed);
        let speed = (done - start) as f64 / t0.elapsed().as_secs_f64();
        eprint!(
            "\r{done}/{target}회 | {speed:.0}회/초 | 남은 시간 {:.1}분   ",
            target.saturating_sub(done) as f64 / speed / 60.0
        );
        if done - last_save >= save_every {
            trainer.save(&model).expect("저장 실패");
            last_save = done;
        }
    }
    trainer.save(&model).expect("저장 실패");
    eprintln!("\n저장 완료: {model} (누적 {}회, 상황 {}개)", trainer.iterations.load(Ordering::Relaxed), trainer.len());
}
