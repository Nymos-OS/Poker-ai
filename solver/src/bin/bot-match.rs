//! 봇끼리 대결 (같은 카드로 자리를 바꿔 두 번 치는 듀플리케이트 방식).
//!
//! bot-match --hands 200 --a engine --b caller [--blueprint models/blueprint.json.gz] [--blueprint-b B쪽.json.gz] [--fast] [--cfg-a '{"range_floor":0.05}'] [--cfg-b ...]
//! 상대 종류: engine, caller (항상 체크/콜), raiser (자주 팟 베팅), equity (승률로만 판단)
use gto_solver::bot::{Act, Config, Engine, Real, Reply, Request};
use gto_solver::cards::{card_str, Card};
use gto_solver::eval::evaluate;
use gto_solver::holdem::{equity, Rng, Trainer};
use std::time::Instant;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

enum Bot {
    Engine(Box<Engine>),
    Caller,
    Raiser(Rng),
    Equity(Rng),
}

fn fast_cfg() -> Config {
    let mut c = Config::default();
    c.flop.solve_ms = std::env::var("FLOP_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    c.turn.solve_ms = std::env::var("TURN_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(700);
    c.river.solve_ms = std::env::var("RIVER_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(250);
    c.refine_ms = 150;
    c
}

/// 설정 일부를 JSON으로 덮어쓴다 (예: {"range_floor":0.05})
fn patch(c: Config, over: &Option<String>) -> Config {
    let Some(o) = over else { return c };
    let mut v = serde_json::to_value(&c).unwrap();
    let o: serde_json::Value = serde_json::from_str(o).expect("--cfg 형식");
    for (k, x) in o.as_object().expect("--cfg는 객체") {
        v[k] = x.clone();
    }
    serde_json::from_value(v).expect("--cfg 값")
}

fn make(kind: &str, bp: &Option<String>, fast: bool, seed: u64, over: &Option<String>) -> Bot {
    match kind {
        "engine" => {
            let t = bp.as_ref().and_then(|p| Trainer::load(p).ok());
            Bot::Engine(Box::new(Engine::new(patch(if fast { fast_cfg() } else { Config::default() }, over), t, seed)))
        }
        "bponly" => {
            let t = bp.as_ref().and_then(|p| Trainer::load(p).ok());
            let mut c = fast_cfg();
            c.blueprint_through = 3;
            Bot::Engine(Box::new(Engine::new(c, t, seed)))
        }
        "caller" => Bot::Caller,
        "raiser" => Bot::Raiser(Rng::new(seed)),
        "equity" => Bot::Equity(Rng::new(seed)),
        k => panic!("알 수 없는 봇: {k}"),
    }
}

fn act(bot: &mut Bot, st: &Real, req: &Request, hole: [Card; 2], board: &[Card]) -> Act {
    let to_call = st.to_call();
    let p = st.to_act;
    let simple = |k: &str| Act::new(k, 0.0);
    match bot {
        Bot::Engine(e) => match gto_solver::bot::decide_chips(e, req) {
            Ok(Reply { kind, to, info }) => {
                if std::env::var("BOT_VERBOSE").is_ok() {
                    eprintln!("    엔진: {info}");
                }
                Act::new(&kind, to)
            }
            Err(err) => {
                eprintln!("엔진 오류: {err}");
                simple(if to_call > 0.0 { "fold" } else { "check" })
            }
        },
        Bot::Caller => simple(if to_call > 0.0 { "call" } else { "check" }),
        Bot::Raiser(rng) => {
            if st.can_raise() && rng.unit() < 0.4 {
                Act::new("raise", st.street_bet[1 - p] + st.pot() + to_call)
            } else {
                simple(if to_call > 0.0 { "call" } else { "check" })
            }
        }
        Bot::Equity(rng) => {
            let eq = equity(hole, board, 200, rng) as f64;
            let odds = if to_call > 0.0 { to_call / (st.pot() + to_call) } else { 0.0 };
            if eq > 0.7 && st.can_raise() {
                Act::new("raise", st.street_bet[1 - p] + 0.75 * (st.pot() + to_call))
            } else if to_call <= 0.0 {
                simple("check")
            } else if eq > odds {
                simple("call")
            } else {
                simple("fold")
            }
        }
    }
}

/// 한 핸드. bots[0]은 버튼 자리. 버튼 자리 기준 손익(칩) 반환
fn play(bots: [&mut Bot; 2], deck: &[Card], hand_no: usize, verbose: bool) -> f64 {
    let (sb, bb, stack) = (1.0, 2.0, 200.0);
    let holes = [[deck[0], deck[1]], [deck[2], deck[3]]];
    let board_all = &deck[4..9];
    let mut st = Real::new(sb, bb, [stack, stack]);
    let mut actions: Vec<Act> = Vec::new();
    let [b0, b1] = bots;
    let bots = [b0, b1];
    while !st.is_over() {
        let p = st.to_act;
        let nb = [0, 3, 4, 5][st.street];
        let board = &board_all[..nb];
        let req = Request {
            hole: holes[p].iter().map(|&c| card_str(c)).collect(),
            board: board.iter().map(|&c| card_str(c)).collect(),
            sb,
            bb,
            stacks: [stack, stack],
            me: p,
            actions: actions.clone(),
            hand_id: Some(format!("h{hand_no}")),
            time_ms: None,
        };
        let a = act(bots[p], &st, &req, holes[p], board);
        if verbose {
            eprintln!("  {} {:?}", if p == 0 { "버튼" } else { "BB" }, a);
        }
        let mut a2 = a.clone();
        if st.apply(&a).is_err() {
            a2 = Act::new(if st.to_call() > 0.0 { "fold" } else { "check" }, 0.0);
            st.apply(&a2).unwrap();
        }
        actions.push(a2);
    }
    if st.folded >= 0 {
        return if st.folded == 0 { -st.committed[0] } else { st.committed[1] };
    }
    let score = |h: [Card; 2]| {
        let mut c = h.to_vec();
        c.extend_from_slice(board_all);
        evaluate(&c)
    };
    let (s0, s1) = (score(holes[0]), score(holes[1]));
    // 올인 등으로 투입액이 다르면 적은 쪽 기준
    let at_risk = st.committed[0].min(st.committed[1]);
    if s0 > s1 { at_risk } else if s1 > s0 { -at_risk } else { 0.0 }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let hands: usize = arg(&args, "--hands").and_then(|v| v.parse().ok()).unwrap_or(100);
    let ka = arg(&args, "--a").unwrap_or_else(|| "engine".into());
    let kb = arg(&args, "--b").unwrap_or_else(|| "caller".into());
    let bp = arg(&args, "--blueprint");
    let bp_b = arg(&args, "--blueprint-b").or_else(|| bp.clone());
    let fast = args.iter().any(|a| a == "--fast");
    let verbose = args.iter().any(|a| a == "-v");
    let seed: u64 = arg(&args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(7);
    let mut a = make(&ka, &bp, fast, 11, &arg(&args, "--cfg-a"));
    let mut b = make(&kb, &bp_b, fast, 22, &arg(&args, "--cfg-b"));
    let mut rng = Rng::new(seed);
    let mut total = 0.0f64;
    let mut sq = 0.0f64;
    let t0 = Instant::now();
    let mut deck: Vec<Card> = (0..52).collect();
    for h in 0..hands {
        rng.shuffle(&mut deck);
        // 같은 카드로 자리 바꿔 두 번
        let x = play([&mut a, &mut b], &deck, 2 * h, verbose);
        let y = -play([&mut b, &mut a], &deck, 2 * h + 1, verbose);
        let v = (x + y) / 2.0 / 2.0; // BB 단위, 두 핸드 평균
        total += v;
        sq += v * v;
        if (h + 1) % 10 == 0 || h + 1 == hands {
            let n = (h + 1) as f64;
            let mean = total / n;
            let sd = ((sq / n - mean * mean).max(0.0) / n).sqrt();
            eprintln!(
                "{:>5}판 | {ka} 기준 {:+.1} BB/100 (±{:.1}) | {:.0}초",
                (h + 1) * 2,
                mean * 100.0,
                sd * 100.0 * 1.96,
                t0.elapsed().as_secs_f32()
            );
        }
    }
}
