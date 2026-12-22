//! 이론적인 정답이 알려진 문제로 솔버 검증.
use gto_solver::cards::{mask_of, parse_cards};
use gto_solver::range::parse_range;
use gto_solver::solver::{average_strategy, Game};
use gto_solver::tree::{Action, BetSizes, TreeConfig};

fn sizes(bet: &[f32]) -> [BetSizes; 3] {
    let s = BetSizes { bet: bet.to_vec(), raise: vec![] };
    [s.clone(), s.clone(), s]
}

/// 리버, IP는 넛(셋)과 에어만, OOP는 블러프캐처만.
/// 팟 사이즈 베팅이면 이론상: IP는 밸류:블러프 = 2:1, OOP는 50% 콜.
#[test]
fn river_polarized_vs_bluffcatcher() {
    let board = parse_cards("KhQd7c4s2h").unwrap();
    let bm = mask_of(&board);
    let oop = parse_range("QJ", bm).unwrap(); // 원페어 (블러프캐처)
    let ip = parse_range("KK,65s", bm).unwrap(); // 셋 3콤보 + 에어 4콤보
    // 스택 = 팟 → 팟 베팅이 곧 올인
    let cfg = TreeConfig { pot: 100.0, stack: 100.0, sizes: sizes(&[1.0]), max_raises: 1, allin_threshold: 1.0, compress: false, start: None };
    let mut g = Game::new(board, [oop, ip], cfg).unwrap();
    for _ in 0..2000 {
        g.run_iteration();
    }
    let (_, pct) = g.exploitability();
    assert!(pct < 0.5, "착취도 {pct}%");

    // OOP 체크 후 IP 노드
    let root = g.action_node(&[]).unwrap();
    let check = root.actions.iter().position(|a| *a == Action::Check).unwrap();
    let ip_node = g.action_node(&[check]).unwrap();
    let bet = ip_node.actions.iter().position(|a| matches!(a, Action::AllIn(_))).unwrap();
    let n = g.hands[1].len();
    let avg = average_strategy(&ip_node.strat_sum.get(), ip_node.actions.len(), n);
    let (mut value_bet, mut value_n, mut bluff_bet, mut bluff_n) = (0.0, 0.0, 0.0, 0.0);
    for h in 0..n {
        let is_set = g.hands[1][h].0 / 4 == 11; // K
        let f = avg[bet * n + h];
        if is_set { value_bet += f; value_n += 1.0; } else { bluff_bet += f; bluff_n += 1.0; }
    }
    println!("셋 베팅 {:.3}, 에어 베팅 {:.3}", value_bet / value_n, bluff_bet / bluff_n);
    assert!(value_bet / value_n > 0.97);
    // 블러프 콤보 = 셋 3콤보 × 1/2 = 1.5 → 에어 4콤보 중 37.5%
    assert!((bluff_bet / bluff_n - 0.375).abs() < 0.05);

    // IP 베팅에 대한 OOP 콜 비율 50%
    let facing = g.action_node(&[check, bet]).unwrap();
    let call = facing.actions.iter().position(|a| *a == Action::Call).unwrap();
    let m = g.hands[0].len();
    let avg = average_strategy(&facing.strat_sum.get(), facing.actions.len(), m);
    let call_freq: f32 = (0..m).map(|h| avg[call * m + h]).sum::<f32>() / m as f32;
    println!("OOP 콜 {:.3}", call_freq);
    assert!((call_freq - 0.5).abs() < 0.05);
}

/// 대칭 레인지라면 게임 값이 0 근처이고, 착취도가 계속 줄어야 한다 (턴 → 리버 찬스 포함).
#[test]
fn turn_converges() {
    let board = parse_cards("Kh9d5c2s").unwrap();
    let bm = mask_of(&board);
    let r = "AA,KK,99,55,AK,KQ,QJ,JT,T9,87s,65s";
    let oop = parse_range(r, bm).unwrap();
    let ip = parse_range(r, bm).unwrap();
    let cfg = TreeConfig { pot: 20.0, stack: 90.0, sizes: sizes(&[0.5, 1.0]), max_raises: 2, allin_threshold: 0.67, compress: false, start: None };
    let mut g = Game::new(board, [oop, ip], cfg).unwrap();
    let mut first = None;
    for _ in 0..200 {
        g.run_iteration();
        if g.iterations == 10 {
            first = Some(g.exploitability().1);
        }
    }
    let last = g.exploitability().1;
    println!("10회 {:.3}% → 200회 {:.3}%", first.unwrap(), last);
    assert!(last < first.unwrap());
    assert!(last < 1.0);
}
