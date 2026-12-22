//! 대회용 봇 실행기: 한 줄에 JSON 요청 하나를 받아 한 줄 JSON 답을 낸다.
//!
//! poker-bot [--blueprint models/blueprint.json.gz] [--config bot.json]
//! 요청 예: {"hole":"AsKd","board":"","sb":1,"bb":2,"stacks":[200,200],"me":0,"actions":[]}
//! 답 예:   {"kind":"raise","to":6.0,"info":"..."}
use gto_solver::bot::{decide_chips, Config, Engine, Request};
use std::io::{BufRead, Write};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bp_path = arg(&args, "--blueprint").unwrap_or_else(|| "models/blueprint.json.gz".into());
    // 쉼표로 여러 개: 스택 깊이가 다른 블루프린트 (핸드마다 가까운 것을 쓴다)
    let mut bps = Vec::new();
    for p in bp_path.split(',').filter(|p| !p.is_empty()) {
        match gto_solver::holdem::Trainer::load(p) {
            Ok(t) => {
                eprintln!("블루프린트 {p}: {}BB, 누적 {}회", t.stack / gto_solver::holdem::BIG_BLIND, t.iterations.load(std::sync::atomic::Ordering::Relaxed));
                bps.push(t)
            }
            Err(e) => eprintln!("블루프린트 못 읽음 ({p}: {e})"),
        }
    }
    if bps.is_empty() {
        eprintln!("블루프린트 없음 → 프리플랍은 승률로만 판단");
    }
    let cfg: Config = match arg(&args, "--config") {
        Some(p) => serde_json::from_str(&std::fs::read_to_string(&p).expect("설정 파일")).expect("설정 형식"),
        None => Config::default(),
    };
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    let mut engine = Engine::with_pool(cfg, bps, seed);
    eprintln!("준비 완료");
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = serde_json::from_str::<Request>(&line)
            .map_err(|e| format!("요청 형식: {e}"))
            .and_then(|r| decide_chips(&mut engine, &r));
        let json = match reply {
            Ok(r) => serde_json::to_string(&r).unwrap(),
            Err(e) => serde_json::json!({"kind": "error", "to": 0, "info": e}).to_string(),
        };
        writeln!(out, "{json}").ok();
        out.flush().ok();
    }
}
