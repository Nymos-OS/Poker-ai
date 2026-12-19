//! Discounted CFR (DCFR) 벡터 솔버.
//!
//! 각 노드에서 "핸드별" 후회값을 한 번에 갱신한다. 턴/리버 카드는 전부 열거(샘플링 없음)해서
//! 결과가 정확하게 수렴하고, 착취도(exploitability)로 정답과의 거리를 잰다.

use crate::cards::{mask_of, Card};
use crate::eval::evaluate;
use crate::tree::{collect_river_boards, Builder, Node, TreeConfig};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// 한 리버 보드에서 각 플레이어 핸드를 강도순으로 정렬한 표
struct ShowdownTable {
    /// (강도, 핸드 인덱스), 오름차순. 보드와 겹치는 핸드는 빠짐.
    sorted: [Vec<(u32, u32)>; 2],
}

pub struct Game {
    pub board: Vec<Card>,
    pub cfg: TreeConfig,
    pub hands: [Vec<(Card, Card)>; 2],
    pub init_reach: [Vec<f32>; 2],
    pub hand_mask: [Vec<u64>; 2],
    /// 상대 레인지에서 같은 콤보의 인덱스
    same: [Vec<Option<usize>>; 2],
    showdown: HashMap<u64, ShowdownTable>,
    pub root: Node,
    pub action_nodes: usize,
    pub iterations: u32,
}

// DCFR 기본 파라미터 (Brown & Sandholm 2019)
const ALPHA: f64 = 1.5;
const BETA: f64 = 0.0;
const GAMMA: f64 = 2.0;

struct Discount {
    pos: f32,
    neg: f32,
    strat: f32,
}

impl Discount {
    fn at(t: u32) -> Self {
        let t = t as f64;
        let pa = t.powf(ALPHA);
        let nb = t.powf(BETA);
        Self {
            pos: (pa / (pa + 1.0)) as f32,
            neg: (nb / (nb + 1.0)) as f32,
            strat: (t / (t + 1.0)).powf(GAMMA) as f32,
        }
    }
}

impl Game {
    pub fn new(board: Vec<Card>, ranges: [Vec<(Card, Card, f32)>; 2], cfg: TreeConfig) -> Result<Self, String> {
        if !(3..=5).contains(&board.len()) {
            return Err("보드는 3~5장".into());
        }
        if ranges[0].is_empty() || ranges[1].is_empty() {
            return Err("레인지가 비어 있음".into());
        }
        let hands = [
            ranges[0].iter().map(|&(a, b, _)| (a, b)).collect::<Vec<_>>(),
            ranges[1].iter().map(|&(a, b, _)| (a, b)).collect::<Vec<_>>(),
        ];
        let init_reach = [
            ranges[0].iter().map(|x| x.2).collect(),
            ranges[1].iter().map(|x| x.2).collect(),
        ];
        let hand_mask: [Vec<u64>; 2] = [
            hands[0].iter().map(|&(a, b)| mask_of(&[a, b])).collect(),
            hands[1].iter().map(|&(a, b)| mask_of(&[a, b])).collect(),
        ];
        let same_of = |p: usize| -> Vec<Option<usize>> {
            let other: HashMap<(Card, Card), usize> =
                hands[1 - p].iter().enumerate().map(|(i, &h)| (h, i)).collect();
            hands[p].iter().map(|h| other.get(h).copied()).collect()
        };
        let same = [same_of(0), same_of(1)];

        let mut b = Builder::new(&cfg, [hands[0].len(), hands[1].len()]);
        let root = b.build(&board);
        let action_nodes = b.action_nodes;

        let mut boards = HashSet::new();
        collect_river_boards(&root, &mut boards);
        let showdown: HashMap<u64, ShowdownTable> = boards
            .into_par_iter()
            .map(|bm| {
                let bcards: Vec<Card> = (0..52u8).filter(|c| bm & (1u64 << c) != 0).collect();
                let mk = |p: usize| -> Vec<(u32, u32)> {
                    let mut v: Vec<(u32, u32)> = hands[p]
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| hand_mask[p][*i] & bm == 0)
                        .map(|(i, &(a, c))| {
                            let mut cs = bcards.clone();
                            cs.push(a);
                            cs.push(c);
                            (evaluate(&cs), i as u32)
                        })
                        .collect();
                    v.sort_unstable();
                    v
                };
                (bm, ShowdownTable { sorted: [mk(0), mk(1)] })
            })
            .collect();

        Ok(Self { board, cfg, hands, init_reach, hand_mask, same, showdown, root, action_nodes, iterations: 0 })
    }

    /// 대략적인 메모리 사용량 (바이트)
    pub fn memory_bytes(&self) -> usize {
        fn walk(n: &Node) -> usize {
            match n {
                Node::Action(a) => a.regrets.bytes() + a.strat_sum.bytes() + a.children.iter().map(walk).sum::<usize>(),
                Node::Chance(c) => c.children.iter().map(walk).sum(),
                _ => 0,
            }
        }
        walk(&self.root)
    }

    // ------------------------------------------------------------ 학습

    pub fn run_iteration(&mut self) {
        self.iterations += 1;
        let d = Discount::at(self.iterations);
        // root를 잠시 빼서, 나머지 필드는 읽기 전용으로 공유
        let mut root = std::mem::replace(&mut self.root, Node::Fold { folder: 0, committed: [0.0; 2] });
        let ctx = Ctx { g: self as *const Game };
        for trav in 0..2 {
            ctx.cfr(&mut root, trav, &self.init_reach[trav], &self.init_reach[1 - trav], &d);
        }
        self.root = root;
    }

    /// 착취도: 두 플레이어가 상대 평균 전략에 최선으로 대응했을 때 얻는 평균 이득. (칩, 팟 대비 %)
    pub fn exploitability(&self) -> (f32, f32) {
        let ctx = Ctx { g: self as *const Game };
        let mut total = 0.0f64;
        for p in 0..2 {
            let br = ctx.best_response(&self.root, p, &self.init_reach[1 - p]);
            total += self.weighted_value(p, &br);
        }
        let expl = (total / 2.0) as f32;
        (expl, expl / self.cfg.pot * 100.0)
    }

    /// 평균 전략끼리 붙었을 때 각 핸드의 기대값(칩)
    pub fn hand_ev(&self, p: usize) -> Vec<f32> {
        let ctx = Ctx { g: self as *const Game };
        let v = ctx.evaluate_avg(&self.root, p, &self.init_reach[p], &self.init_reach[1 - p]);
        // 핸드별로 상대 레인지 크기로 나눠 '그 핸드를 들었을 때' 기대값으로
        let opp = &self.init_reach[1 - p];
        let (total, card) = card_sums(&self.hands[1 - p], opp);
        (0..self.hands[p].len())
            .map(|h| {
                let (a, b) = self.hands[p][h];
                let mut w = total - card[a as usize] - card[b as usize];
                if let Some(o) = self.same[p][h] {
                    w += opp[o] as f64;
                }
                if w > 0.0 { (v[h] as f64 / w) as f32 } else { 0.0 }
            })
            .collect()
    }

    fn weighted_value(&self, p: usize, cfv: &[f32]) -> f64 {
        let num: f64 = cfv.iter().zip(&self.init_reach[p]).map(|(&v, &r)| v as f64 * r as f64).sum();
        num / self.pair_weight()
    }

    /// 겹치지 않는 (OOP 핸드, IP 핸드) 쌍의 비중 합
    fn pair_weight(&self) -> f64 {
        let (total, card) = card_sums(&self.hands[1], &self.init_reach[1]);
        (0..self.hands[0].len())
            .map(|h| {
                let (a, b) = self.hands[0][h];
                let mut w = total - card[a as usize] - card[b as usize];
                if let Some(o) = self.same[0][h] {
                    w += self.init_reach[1][o] as f64;
                }
                w * self.init_reach[0][h] as f64
            })
            .sum()
    }
}

fn card_sums(hands: &[(Card, Card)], reach: &[f32]) -> (f64, [f64; 52]) {
    let mut card = [0f64; 52];
    let mut total = 0f64;
    for (i, &(a, b)) in hands.iter().enumerate() {
        let r = reach[i] as f64;
        total += r;
        card[a as usize] += r;
        card[b as usize] += r;
    }
    (total, card)
}

#[inline]
fn regret_match(regrets: &[f32], n_a: usize, n_h: usize) -> Vec<f32> {
    let mut s = vec![0f32; n_a * n_h];
    for h in 0..n_h {
        let mut sum = 0f32;
        for a in 0..n_a {
            let r = regrets[a * n_h + h].max(0.0);
            s[a * n_h + h] = r;
            sum += r;
        }
        if sum > 0.0 {
            for a in 0..n_a {
                s[a * n_h + h] /= sum;
            }
        } else {
            let u = 1.0 / n_a as f32;
            for a in 0..n_a {
                s[a * n_h + h] = u;
            }
        }
    }
    s
}

pub fn average_strategy(strat_sum: &[f32], n_a: usize, n_h: usize) -> Vec<f32> {
    let mut s = vec![0f32; n_a * n_h];
    for h in 0..n_h {
        let sum: f32 = (0..n_a).map(|a| strat_sum[a * n_h + h]).sum();
        for a in 0..n_a {
            s[a * n_h + h] = if sum > 0.0 { strat_sum[a * n_h + h] / sum } else { 1.0 / n_a as f32 };
        }
    }
    s
}

/// 트리 탐색 중 읽기 전용 데이터 접근용. (root만 가변으로 따로 넘김)
#[derive(Clone, Copy)]
struct Ctx {
    g: *const Game,
}
unsafe impl Send for Ctx {}
unsafe impl Sync for Ctx {}

impl Ctx {
    #[inline]
    fn g(&self) -> &Game {
        unsafe { &*self.g }
    }

    fn terminal(&self, node: &Node, p: usize, opp_reach: &[f32]) -> Vec<f32> {
        let g = self.g();
        let q = 1 - p;
        let n = g.hands[p].len();
        let mut out = vec![0f32; n];
        match node {
            Node::Fold { folder, committed } => {
                let payoff = if *folder == p { -committed[p] } else { committed[q] } as f64;
                let (total, card) = card_sums(&g.hands[q], opp_reach);
                for h in 0..n {
                    let (a, b) = g.hands[p][h];
                    let mut w = total - card[a as usize] - card[b as usize];
                    if let Some(o) = g.same[p][h] {
                        w += opp_reach[o] as f64;
                    }
                    out[h] = (payoff * w) as f32;
                }
            }
            Node::Showdown { committed, board_mask } => {
                let t = &g.showdown[board_mask];
                let (sp, sq) = (&t.sorted[p], &t.sorted[q]);
                let win = committed[q] as f64;
                let lose = committed[p] as f64;
                // 나보다 약한 상대 핸드 비중
                let mut card = [0f64; 52];
                let mut cum = 0f64;
                let mut j = 0;
                for &(s, h) in sp {
                    while j < sq.len() && sq[j].0 < s {
                        let o = sq[j].1 as usize;
                        let r = opp_reach[o] as f64;
                        let (a, b) = g.hands[q][o];
                        cum += r;
                        card[a as usize] += r;
                        card[b as usize] += r;
                        j += 1;
                    }
                    let (a, b) = g.hands[p][h as usize];
                    out[h as usize] = (win * (cum - card[a as usize] - card[b as usize])) as f32;
                }
                // 나보다 강한 상대 핸드 비중
                let mut card = [0f64; 52];
                let mut cum = 0f64;
                let mut j = sq.len();
                for &(s, h) in sp.iter().rev() {
                    while j > 0 && sq[j - 1].0 > s {
                        let o = sq[j - 1].1 as usize;
                        let r = opp_reach[o] as f64;
                        let (a, b) = g.hands[q][o];
                        cum += r;
                        card[a as usize] += r;
                        card[b as usize] += r;
                        j -= 1;
                    }
                    let (a, b) = g.hands[p][h as usize];
                    out[h as usize] -= (lose * (cum - card[a as usize] - card[b as usize])) as f32;
                }
            }
            _ => unreachable!(),
        }
        out
    }

    /// 찬스 노드: 카드마다 자식을 (병렬로) 계산해서 평균
    fn chance<F>(&self, cards: &[Card], denom: f32, p: usize, reaches: (&[f32], &[f32]), f: F) -> Vec<f32>
    where
        F: Fn(usize, &[f32], &[f32]) -> Vec<f32> + Sync,
    {
        let g = self.g();
        let n = g.hands[p].len();
        let parts: Vec<Vec<f32>> = (0..cards.len())
            .into_par_iter()
            .map(|i| {
                let bit = 1u64 << cards[i];
                let tr: Vec<f32> = reaches.0.iter().enumerate()
                    .map(|(h, &r)| if g.hand_mask[p][h] & bit != 0 { 0.0 } else { r }).collect();
                let or: Vec<f32> = reaches.1.iter().enumerate()
                    .map(|(h, &r)| if g.hand_mask[1 - p][h] & bit != 0 { 0.0 } else { r }).collect();
                let mut v = f(i, &tr, &or);
                for h in 0..n {
                    if g.hand_mask[p][h] & bit != 0 {
                        v[h] = 0.0;
                    }
                }
                v
            })
            .collect();
        let mut out = vec![0f32; n];
        for v in parts {
            for h in 0..n {
                out[h] += v[h];
            }
        }
        let inv = 1.0 / denom;
        out.iter_mut().for_each(|x| *x *= inv);
        out
    }

    fn cfr(&self, node: &mut Node, p: usize, trav_reach: &[f32], opp_reach: &[f32], d: &Discount) -> Vec<f32> {
        match node {
            Node::Fold { .. } | Node::Showdown { .. } => self.terminal(node, p, opp_reach),
            Node::Chance(c) => {
                let children = ChildPtrs(c.children.as_mut_ptr());
                let ctx = *self;
                self.chance(&c.cards, c.denom, p, (trav_reach, opp_reach), move |i, tr, or| {
                    // SAFETY: 카드마다 서로 다른 자식 노드
                    let child = unsafe { &mut *children.get(i) };
                    ctx.cfr(child, p, tr, or, d)
                })
            }
            Node::Action(a) => {
                let n_a = a.actions.len();
                let n_h = self.g().hands[a.player].len();
                let mut regrets = a.regrets.get();
                let strat = regret_match(&regrets, n_a, n_h);
                if a.player == p {
                    let mut vals = Vec::with_capacity(n_a);
                    for (ai, child) in a.children.iter_mut().enumerate() {
                        let r: Vec<f32> = (0..n_h).map(|h| trav_reach[h] * strat[ai * n_h + h]).collect();
                        vals.push(self.cfr(child, p, &r, opp_reach, d));
                    }
                    let mut node_v = vec![0f32; n_h];
                    for ai in 0..n_a {
                        for h in 0..n_h {
                            node_v[h] += strat[ai * n_h + h] * vals[ai][h];
                        }
                    }
                    let mut ss = a.strat_sum.get();
                    for ai in 0..n_a {
                        for h in 0..n_h {
                            let i = ai * n_h + h;
                            let r = regrets[i];
                            let r = r * if r > 0.0 { d.pos } else { d.neg };
                            regrets[i] = r + vals[ai][h] - node_v[h];
                            ss[i] = ss[i] * d.strat + trav_reach[h] * strat[i];
                        }
                    }
                    a.regrets.set(&regrets);
                    a.strat_sum.set(&ss);
                    node_v
                } else {
                    let n_p = self.g().hands[p].len();
                    let mut out = vec![0f32; n_p];
                    for (ai, child) in a.children.iter_mut().enumerate() {
                        let r: Vec<f32> = (0..n_h).map(|h| opp_reach[h] * strat[ai * n_h + h]).collect();
                        if r.iter().all(|&x| x == 0.0) {
                            continue;
                        }
                        let v = self.cfr(child, p, trav_reach, &r, d);
                        for h in 0..n_p {
                            out[h] += v[h];
                        }
                    }
                    out
                }
            }
        }
    }

    fn best_response(&self, node: &Node, p: usize, opp_reach: &[f32]) -> Vec<f32> {
        match node {
            Node::Fold { .. } | Node::Showdown { .. } => self.terminal(node, p, opp_reach),
            Node::Chance(c) => {
                let dummy = vec![1.0f32; self.g().hands[p].len()];
                self.chance(&c.cards, c.denom, p, (&dummy, opp_reach), |i, _, or| {
                    self.best_response(&c.children[i], p, or)
                })
            }
            Node::Action(a) => {
                let n_a = a.actions.len();
                let n_h = self.g().hands[a.player].len();
                if a.player == p {
                    let mut best = vec![f32::NEG_INFINITY; n_h];
                    for child in &a.children {
                        let v = self.best_response(child, p, opp_reach);
                        for h in 0..n_h {
                            best[h] = best[h].max(v[h]);
                        }
                    }
                    best
                } else {
                    let avg = average_strategy(&a.strat_sum.get(), n_a, n_h);
                    let n_p = self.g().hands[p].len();
                    let mut out = vec![0f32; n_p];
                    for (ai, child) in a.children.iter().enumerate() {
                        let r: Vec<f32> = (0..n_h).map(|h| opp_reach[h] * avg[ai * n_h + h]).collect();
                        let v = self.best_response(child, p, &r);
                        for h in 0..n_p {
                            out[h] += v[h];
                        }
                    }
                    out
                }
            }
        }
    }

    /// 양쪽 다 평균 전략일 때 p의 반사실적 가치
    fn evaluate_avg(&self, node: &Node, p: usize, my_reach: &[f32], opp_reach: &[f32]) -> Vec<f32> {
        match node {
            Node::Fold { .. } | Node::Showdown { .. } => self.terminal(node, p, opp_reach),
            Node::Chance(c) => self.chance(&c.cards, c.denom, p, (my_reach, opp_reach), |i, mr, or| {
                self.evaluate_avg(&c.children[i], p, mr, or)
            }),
            Node::Action(a) => {
                let n_a = a.actions.len();
                let n_h = self.g().hands[a.player].len();
                let avg = average_strategy(&a.strat_sum.get(), n_a, n_h);
                let n_p = self.g().hands[p].len();
                let mut out = vec![0f32; n_p];
                for (ai, child) in a.children.iter().enumerate() {
                    let r: Vec<f32> = (0..n_h).map(|h| avg[ai * n_h + h]).collect();
                    if a.player == p {
                        let v = self.evaluate_avg(child, p, my_reach, opp_reach);
                        for h in 0..n_p {
                            out[h] += r[h] * v[h];
                        }
                    } else {
                        let or: Vec<f32> = (0..n_h).map(|h| opp_reach[h] * r[h]).collect();
                        let v = self.evaluate_avg(child, p, my_reach, &or);
                        for h in 0..n_p {
                            out[h] += v[h];
                        }
                    }
                }
                out
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ChildPtrs(*mut Node);
unsafe impl Send for ChildPtrs {}
unsafe impl Sync for ChildPtrs {}
impl ChildPtrs {
    #[inline]
    fn get(&self, i: usize) -> *mut Node {
        unsafe { self.0.add(i) }
    }
}

// ------------------------------------------------------------ 결과 내보내기

use serde::Serialize;

#[derive(Serialize)]
pub struct HandStrategy {
    pub hand: String,
    pub weight: f32,
    /// 액션별 확률 (actions 순서)
    pub strategy: Vec<f64>,
    /// 액션별 기대값 (칩). 이 스팟 시작 팟 기준: 지금 폴드 = 0, 팟을 그대로 가져가면 = 팟
    pub ev: Vec<f64>,
    /// 이 핸드의 GTO 기대값 = 전략 비율로 가중한 액션 EV
    pub ev_total: f64,
}

#[derive(Serialize)]
pub struct NodeDump {
    /// 루트부터의 액션 경로, 예: ["체크", "베팅 50.0 (50%)"]
    pub path: Vec<String>,
    pub player: &'static str,
    pub pot: f32,
    pub actions: Vec<String>,
    /// 레인지 전체의 액션 비율
    pub summary: Vec<f32>,
    pub hands: Vec<HandStrategy>,
    pub children: Vec<NodeDump>,
}

impl Game {
    /// 첫 스트리트(카드가 더 깔리기 전)의 액션 노드들을 depth 단계까지 내보낸다.
    pub fn dump(&self, depth: usize) -> Option<NodeDump> {
        let reach = [self.init_reach[0].clone(), self.init_reach[1].clone()];
        self.dump_node(&self.root, vec![], &reach, depth)
    }

    fn dump_node(&self, node: &Node, path: Vec<String>, reach: &[Vec<f32>; 2], depth: usize) -> Option<NodeDump> {
        let Node::Action(a) = node else { return None };
        let p = a.player;
        let n_a = a.actions.len();
        let n_h = self.hands[p].len();
        let avg = average_strategy(&a.strat_sum.get(), n_a, n_h);
        let labels: Vec<String> = a.actions.iter().map(|x| x.label(a.pot)).collect();
        let total: f32 = reach[p].iter().sum();
        let summary = (0..n_a)
            .map(|ai| if total > 0.0 { (0..n_h).map(|h| reach[p][h] * avg[ai * n_h + h]).sum::<f32>() / total } else { 0.0 })
            .collect();
        // 액션별 기대값: 그 액션을 고른 뒤 양쪽이 평균 전략대로 갔을 때
        let q = 1 - p;
        let ctx = Ctx { g: self as *const Game };
        let (tot_q, card_q) = card_sums(&self.hands[q], &reach[q]);
        let opp_w: Vec<f64> = (0..n_h)
            .map(|h| {
                let (a, b) = self.hands[p][h];
                let mut w = tot_q - card_q[a as usize] - card_q[b as usize];
                if let Some(o) = self.same[p][h] {
                    w += reach[q][o] as f64;
                }
                w
            })
            .collect();
        let offset = self.cfg.pot as f64 / 2.0;
        let evs: Vec<Vec<f32>> = a.children.iter().map(|c| ctx.evaluate_avg(c, p, &reach[p], &reach[q])).collect();
        let r2 = |x: f64| (x * 100.0).round() / 100.0;
        let hands = (0..n_h)
            .filter(|&h| reach[p][h] > 0.0)
            .map(|h| {
                let ev: Vec<f64> = (0..n_a)
                    .map(|ai| if opp_w[h] > 1e-9 { evs[ai][h] as f64 / opp_w[h] + offset } else { 0.0 })
                    .collect();
                let ev_total = (0..n_a).map(|ai| avg[ai * n_h + h] as f64 * ev[ai]).sum();
                HandStrategy {
                    hand: crate::cards::hand_str(self.hands[p][h].0, self.hands[p][h].1),
                    weight: reach[p][h],
                    strategy: (0..n_a).map(|ai| (avg[ai * n_h + h] as f64 * 1000.0).round() / 1000.0).collect(),
                    ev: ev.iter().map(|&x| r2(x)).collect(),
                    ev_total: r2(ev_total),
                }
            })
            .collect();
        let mut children = Vec::new();
        if depth > 0 {
            for (ai, child) in a.children.iter().enumerate() {
                let mut r = reach.clone();
                for h in 0..n_h {
                    r[p][h] *= avg[ai * n_h + h];
                }
                let mut cp = path.clone();
                cp.push(labels[ai].clone());
                if let Some(d) = self.dump_node(child, cp, &r, depth - 1) {
                    children.push(d);
                }
            }
        }
        Some(NodeDump { path, player: if p == 0 { "OOP" } else { "IP" }, pot: a.pot, actions: labels, summary, hands, children })
    }

    /// 액션 인덱스 경로로 노드 찾기 (첫 스트리트 안에서)
    pub fn action_node(&self, path: &[usize]) -> Option<&crate::tree::ActionNode> {
        let mut n = &self.root;
        for &i in path {
            let Node::Action(a) = n else { return None };
            n = a.children.get(i)?;
        }
        if let Node::Action(a) = n { Some(a) } else { None }
    }
}
