//! 브라우저(WebAssembly)용 솔버 입구. wasm-bindgen 없이 메모리 포인터로 JSON을 주고받는다.
//!
//! JS 쪽: alloc(n) 으로 받은 자리에 설정 JSON을 쓰고 solve(ptr, n) 호출 →
//! result_ptr()/result_len() 로 결과 JSON을 읽는다. 진행 상황은 import 한 env.progress(반복, 착취도%)로 알린다.
use gto_solver::cards::{mask_of, parse_card, parse_cards, Card};
use gto_solver::solver::Game;
use gto_solver::tree::{BetSizes, TreeConfig};
use serde::Deserialize;

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn progress(iteration: u32, exploitability_pct: f32);
}

#[derive(Deserialize)]
struct Input {
    board: String,
    /// [["AsKs", 1.0], ...]
    oop: Vec<(String, f32)>,
    ip: Vec<(String, f32)>,
    pot: f32,
    stack: f32,
    sizes: [BetSizes; 3],
    #[serde(default = "d_raises")]
    max_raises: u32,
    #[serde(default = "d_allin")]
    allin_threshold: f32,
    #[serde(default = "d_iters")]
    max_iterations: u32,
    #[serde(default = "d_target")]
    target_exploitability: f32,
    #[serde(default = "d_check")]
    check_every: u32,
    #[serde(default = "d_depth")]
    dump_depth: usize,
}
fn d_raises() -> u32 { 2 }
fn d_allin() -> f32 { 0.67 }
fn d_iters() -> u32 { 150 }
fn d_target() -> f32 { 0.5 }
fn d_check() -> u32 { 10 }
fn d_depth() -> usize { 3 }

static mut RESULT: Vec<u8> = Vec::new();

#[unsafe(no_mangle)]
pub extern "C" fn alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(p: *mut u8, n: usize) {
    unsafe { drop(Vec::from_raw_parts(p, 0, n)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn result_ptr() -> *const u8 {
    #[allow(static_mut_refs)]
    unsafe { RESULT.as_ptr() }
}

#[unsafe(no_mangle)]
pub extern "C" fn result_len() -> usize {
    #[allow(static_mut_refs)]
    unsafe { RESULT.len() }
}

/// 0 = 성공, 1 = 오류 (결과 JSON에 {"error": ...})
#[unsafe(no_mangle)]
pub unsafe extern "C" fn solve(p: *const u8, n: usize) -> u32 {
    let text = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p, n)) };
    let (code, out) = match run(text) {
        Ok(v) => (0, v),
        Err(e) => (1, serde_json::json!({ "error": e })),
    };
    let s = serde_json::to_vec(&out).unwrap();
    #[allow(static_mut_refs)]
    unsafe { RESULT = s };
    code
}

fn combos(list: &[(String, f32)], board: u64) -> Result<Vec<(Card, Card, f32)>, String> {
    let mut out = Vec::new();
    for (h, w) in list {
        if *w <= 0.0 || h.len() != 4 {
            continue;
        }
        let a = parse_card(&h[0..2])?;
        let b = parse_card(&h[2..4])?;
        if board & mask_of(&[a, b]) != 0 || a == b {
            continue;
        }
        out.push((a.max(b), a.min(b), *w));
    }
    Ok(out)
}

fn run(text: &str) -> Result<serde_json::Value, String> {
    let inp: Input = serde_json::from_str(text).map_err(|e| format!("설정: {e}"))?;
    let board = parse_cards(&inp.board)?;
    let bm = mask_of(&board);
    let ranges = [combos(&inp.oop, bm)?, combos(&inp.ip, bm)?];
    let cfg = TreeConfig {
        pot: inp.pot,
        stack: inp.stack,
        sizes: inp.sizes,
        max_raises: inp.max_raises,
        allin_threshold: inp.allin_threshold,
        compress: true,
        start: None,
    };
    let mut g = Game::new(board, ranges, cfg)?;
    let mut expl = (f32::INFINITY, f32::INFINITY);
    while g.iterations < inp.max_iterations {
        g.run_iteration();
        if g.iterations % inp.check_every.max(1) == 0 || g.iterations == inp.max_iterations {
            expl = g.exploitability();
            unsafe { progress(g.iterations, expl.1) };
            if expl.1 <= inp.target_exploitability {
                break;
            }
        } else {
            unsafe { progress(g.iterations, -1.0) };
        }
    }
    Ok(serde_json::json!({
        "board": inp.board,
        "iterations": g.iterations,
        "exploitability_pct_pot": expl.1,
        "tree": g.dump(inp.dump_depth),
    }))
}
