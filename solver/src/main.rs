//! 사용법: gto-solver <설정.json> [결과.json]
use gto_solver::cards::{mask_of, parse_cards};
use gto_solver::range::parse_range;
use gto_solver::solver::Game;
use gto_solver::tree::{BetSizes, TreeConfig};
use serde::Deserialize;
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    board: String,
    oop_range: String,
    ip_range: String,
    pot: f32,
    stack: f32,
    sizes: [BetSizes; 3],
    #[serde(default = "d_max_raises")]
    max_raises: u32,
    #[serde(default = "d_allin")]
    allin_threshold: f32,
    #[serde(default = "d_iters")]
    max_iterations: u32,
    /// 팟 대비 % 착취도 목표 (이보다 낮아지면 멈춤)
    #[serde(default = "d_target")]
    target_exploitability: f32,
    #[serde(default = "d_depth")]
    dump_depth: usize,
    /// 16비트 압축 저장 (메모리 절반)
    #[serde(default)]
    compress: bool,
    /// 착취도를 몇 회마다 잴지
    #[serde(default = "d_check")]
    check_every: u32,
}
fn d_check() -> u32 { 10 }
fn d_max_raises() -> u32 { 3 }
fn d_allin() -> f32 { 0.67 }
fn d_iters() -> u32 { 1000 }
fn d_target() -> f32 { 0.5 }
fn d_depth() -> usize { 3 }

fn main() {
    if let Err(e) = run() {
        eprintln!("오류: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        return Err("사용법: gto-solver <설정.json> [결과.json] [--estimate]".into());
    }
    let text = std::fs::read_to_string(&args[1]).map_err(|e| e.to_string())?;
    let inp: Input = serde_json::from_str(&text).map_err(|e| format!("설정 파일: {e}"))?;
    let board = parse_cards(&inp.board)?;
    let bm = mask_of(&board);
    let ranges = [parse_range(&inp.oop_range, bm)?, parse_range(&inp.ip_range, bm)?];
    let cfg = TreeConfig {
        pot: inp.pot,
        stack: inp.stack,
        sizes: inp.sizes,
        max_raises: inp.max_raises,
        allin_threshold: inp.allin_threshold,
        compress: inp.compress,
        start: None,
    };
    // 메모리 미리 추정: 핸드 수 0으로 트리 모양만 만들어 노드 수를 센다
    {
        let hands = [
            ranges[0].iter().map(|&(a, b, _)| (a, b)).collect::<Vec<_>>(),
            ranges[1].iter().map(|&(a, b, _)| (a, b)).collect::<Vec<_>>(),
        ];
        let weights = [ranges[0].iter().map(|x| x.2).collect::<Vec<_>>(), ranges[1].iter().map(|x| x.2).collect::<Vec<_>>()];
        let (swaps, _) = gto_solver::solver::suit_symmetry(&hands, &weights);
        let mut b = gto_solver::tree::Builder::new(&cfg, [0, 0]).with_swaps(swaps);
        let root = b.build(&board);
        let bpe = if cfg.compress { 6 } else { 8 };
        let per_node = |n: &gto_solver::tree::Node| -> usize {
            fn walk(n: &gto_solver::tree::Node, h: [usize; 2], bpe: usize) -> usize {
                use gto_solver::tree::Node;
                match n {
                    Node::Action(a) => a.actions.len() * h[a.player] * bpe + a.children.iter().map(|c| walk(c, h, bpe)).sum::<usize>(),
                    Node::Chance(c) => c.children.iter().map(|c| walk(c, h, bpe)).sum(),
                    _ => 0,
                }
            }
            walk(n, [ranges[0].len(), ranges[1].len()], bpe)
        };
        let need = per_node(&root) as f64 / 1e9;
        eprintln!("예상: 액션 노드 {}개, 메모리 약 {:.2}GB", b.action_nodes, need);
        if args.iter().any(|a| a == "--estimate") {
            return Ok(());
        }
        let limit: f64 = std::env::var("SOLVER_MAX_GB").ok().and_then(|v| v.parse().ok()).unwrap_or(8.0);
        if need > limit {
            return Err(format!("메모리 {need:.1}GB 필요 (한도 {limit}GB). 베팅 크기를 줄이거나 SOLVER_MAX_GB를 올려줘"));
        }
    }
    let t0 = Instant::now();
    let mut g = Game::new(board, ranges, cfg)?;
    g.chance_sample = std::env::var("CHANCE_SAMPLE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    eprintln!(
        "트리 생성: 액션 노드 {}개, 핸드 OOP {} / IP {}, 메모리 {:.0}MB ({:.1}초)",
        g.action_nodes,
        g.hands[0].len(),
        g.hands[1].len(),
        g.memory_bytes() as f64 / 1e6,
        t0.elapsed().as_secs_f32()
    );
    let mut expl = (f32::INFINITY, f32::INFINITY);
    while g.iterations < inp.max_iterations {
        g.run_iteration();
        if g.iterations % inp.check_every.max(1) == 0 || g.iterations == inp.max_iterations {
            expl = g.exploitability();
            eprintln!("{:>5}회 | 착취도 {:.3}% 팟 | {:.1}초", g.iterations, expl.1, t0.elapsed().as_secs_f32());
            if expl.1 <= inp.target_exploitability {
                break;
            }
        }
    }
    let ev = [g.hand_ev(0), g.hand_ev(1)];
    let out = serde_json::json!({
        "board": inp.board,
        "iterations": g.iterations,
        "exploitability_chips": expl.0,
        "exploitability_pct_pot": expl.1,
        "seconds": t0.elapsed().as_secs_f32(),
        "ev": {
            "oop": g.hands[0].iter().zip(&ev[0]).map(|(&(a, b), &v)| (gto_solver::cards::hand_str(a, b), v)).collect::<std::collections::BTreeMap<_, _>>(),
            "ip": g.hands[1].iter().zip(&ev[1]).map(|(&(a, b), &v)| (gto_solver::cards::hand_str(a, b), v)).collect::<std::collections::BTreeMap<_, _>>(),
        },
        "tree": g.dump(inp.dump_depth),
    });
    let s = serde_json::to_string_pretty(&out).unwrap();
    match args.get(2).filter(|a| !a.starts_with("--")) {
        Some(p) => std::fs::write(p, s).map_err(|e| e.to_string())?,
        None => println!("{s}"),
    }
    Ok(())
}
