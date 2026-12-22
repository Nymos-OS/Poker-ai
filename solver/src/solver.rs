//! Discounted CFR (DCFR) 벡터 솔버.
//!
//! 각 노드에서 "핸드별" 후회값을 한 번에 갱신한다. 턴/리버 카드는 전부 열거(샘플링 없음)해서
//! 결과가 정확하게 수렴하고, 착취도(exploitability)로 정답과의 거리를 잰다.

use crate::cards::{mask_of, Card};
use crate::eval::evaluate;
use crate::tree::{collect_river_boards, Builder, Node, TreeConfig};
#[cfg(feature = "native")]
use rayon::prelude::*;

/// 0..n 을 (가능하면 병렬로) 계산
#[cfg(feature = "native")]
fn pmap<T: Send, F: Fn(usize) -> T + Sync + Send>(n: usize, f: F) -> Vec<T> {
    (0..n).into_par_iter().map(f).collect()
}
#[cfg(not(feature = "native"))]
fn pmap<T, F: Fn(usize) -> T>(n: usize, f: F) -> Vec<T> {
    (0..n).map(f).collect()
}
use std::collections::{HashMap, HashSet};

/// 한 리버 보드에서 각 플레이어 핸드를 강도순으로 정렬한 표
struct ShowdownTable {
    /// 강도 오름차순. 보드와 겹치는 핸드는 빠짐.
    sorted: [Vec<Entry>; 2],
}

#[derive(Clone, Copy)]
struct Entry {
    strength: u32,
    idx: u16,
    c1: u8,
    c2: u8,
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
    /// perm[p][a*4+b][h] = 무늬 a,b를 바꾼 핸드의 인덱스 (대칭인 쌍만)
    perm: [Vec<Vec<u32>>; 2],
    pub root: Node,
    pub action_nodes: usize,
    pub iterations: u32,
    /// 0보다 크면 CFR 반복에서 찬스 노드마다 이만큼의 카드만 뽑아 계산한다 (공개 카드 샘플링).
    /// 플랍에서 반복 한 번이 수십 배 싸져 짧은 시간에 훨씬 많이 돈다. 착취도 계산은 항상 전부 본다.
    pub chance_sample: usize,
}

fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

// DCFR 기본 파라미터 (Brown & Sandholm 2019)
const ALPHA: f64 = 1.5;
const BETA: f64 = 0.0;
// 평균 전략 가중치: 플랍 300회 시험에서 γ=3 1.01% → γ=8 0.48% (팟 대비 착취도)
const GAMMA: f64 = 8.0;

struct Discount {
    pos: f32,
    neg: f32,
    strat: f32,
}

impl Discount {
    fn at(t: u32) -> Self {
        let (alpha, beta, gamma) = (ALPHA, BETA, GAMMA);
        let t = t as f64;
        let pa = t.powf(alpha);
        let nb = t.powf(beta);
        Self {
            pos: (pa / (pa + 1.0)) as f32,
            neg: (nb / (nb + 1.0)) as f32,
            strat: (t / (t + 1.0)).powf(gamma) as f32,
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

        let (swaps, perm) = suit_symmetry(&hands, &init_reach);
        let mut b = Builder::new(&cfg, [hands[0].len(), hands[1].len()]).with_swaps(swaps);
        let root = b.build(&board);
        let action_nodes = b.action_nodes;

        let mut boards = HashSet::new();
        collect_river_boards(&root, &mut boards);
        let boards: Vec<u64> = boards.into_iter().collect();
        let showdown: HashMap<u64, ShowdownTable> = pmap(boards.len(), |bi| {
                let bm = boards[bi];
                let bcards: Vec<Card> = (0..52u8).filter(|c| bm & (1u64 << c) != 0).collect();
                let mk = |p: usize| -> Vec<Entry> {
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
                    v.into_iter()
                        .map(|(st, i)| {
                            let (c1, c2) = hands[p][i as usize];
                            Entry { strength: st, idx: i as u16, c1, c2 }
                        })
                        .collect()
                };
                (bm, ShowdownTable { sorted: [mk(0), mk(1)] })
            })
            .into_iter()
            .collect();

        Ok(Self { board, cfg, hands, init_reach, hand_mask, same, showdown, perm, root, action_nodes, iterations: 0, chance_sample: 0 })
    }

    /// 대략적인 메모리 사용량 (바이트)
    pub fn memory_bytes(&self) -> usize {
        fn walk(n: &Node) -> usize {
            match n {
                Node::Action(a) => a.regrets.len() * 4 + a.strat_sum.bytes() + a.children.iter().map(walk).sum::<usize>(),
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

/// 두 레인지가 무늬 a,b를 바꿔도 같은지, 같으면 핸드 인덱스 대응표
pub fn suit_symmetry(hands: &[Vec<(Card, Card)>; 2], reach: &[Vec<f32>; 2]) -> ([[bool; 4]; 4], [Vec<Vec<u32>>; 2]) {
    let sw = |c: Card, a: u8, b: u8| -> Card {
        let su = c % 4;
        if su == a { c - a + b } else if su == b { c - b + a } else { c }
    };
    let key = |x: Card, y: Card| if x > y { (x, y) } else { (y, x) };
    let mut swaps = [[false; 4]; 4];
    let mut perm: [Vec<Vec<u32>>; 2] = [vec![Vec::new(); 16], vec![Vec::new(); 16]];
    if std::env::var("SOLVER_NO_ISO").is_ok() {
        return (swaps, perm);
    }
    for a in 0..4u8 {
        for b in a + 1..4u8 {
            let mut good = true;
            let mut tables = [Vec::new(), Vec::new()];
            for p in 0..2 {
                let idx: HashMap<(Card, Card), usize> =
                    hands[p].iter().enumerate().map(|(i, &(x, y))| (key(x, y), i)).collect();
                for (i, &(x, y)) in hands[p].iter().enumerate() {
                    match idx.get(&key(sw(x, a, b), sw(y, a, b))) {
                        Some(&j) if (reach[p][j] - reach[p][i]).abs() <= 1e-6 => tables[p].push(j as u32),
                        _ => {
                            good = false;
                            break;
                        }
                    }
                }
                if !good {
                    break;
                }
            }
            if good {
                swaps[a as usize][b as usize] = true;
                let [t0, t1] = tables;
                perm[0][(a * 4 + b) as usize] = t0;
                perm[1][(a * 4 + b) as usize] = t1;
            }
        }
    }
    (swaps, perm)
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
                for e in sp {
                    while j < sq.len() && sq[j].strength < e.strength {
                        let o = sq[j];
                        let r = opp_reach[o.idx as usize] as f64;
                        cum += r;
                        card[o.c1 as usize] += r;
                        card[o.c2 as usize] += r;
                        j += 1;
                    }
                    out[e.idx as usize] = (win * (cum - card[e.c1 as usize] - card[e.c2 as usize])) as f32;
                }
                // 나보다 강한 상대 핸드 비중
                let mut card = [0f64; 52];
                let mut cum = 0f64;
                let mut j = sq.len();
                for e in sp.iter().rev() {
                    while j > 0 && sq[j - 1].strength > e.strength {
                        let o = sq[j - 1];
                        let r = opp_reach[o.idx as usize] as f64;
                        cum += r;
                        card[o.c1 as usize] += r;
                        card[o.c2 as usize] += r;
                        j -= 1;
                    }
                    out[e.idx as usize] -= (lose * (cum - card[e.c1 as usize] - card[e.c2 as usize])) as f32;
                }
            }
            _ => unreachable!(),
        }
        out
    }

    /// 찬스 노드: 대표 카드마다 자식을 (병렬로) 계산하고, 무늬만 다른 카드는 핸드를 바꿔 끼워 더한다
    fn chance<F>(&self, c: &crate::tree::ChanceNode, p: usize, reaches: (&[f32], &[f32]), f: F) -> Vec<f32>
    where
        F: Fn(usize, &[f32], &[f32]) -> Vec<f32> + Sync,
    {
        let all: Vec<usize> = (0..c.cards.len()).collect();
        self.chance_on(c, p, reaches, f, &all, 1.0)
    }

    /// 대표 카드 중 idx만 계산하고 scale을 곱한다 (샘플링이면 scale = 전체 수 / 뽑은 수)
    fn chance_on<F>(&self, c: &crate::tree::ChanceNode, p: usize, reaches: (&[f32], &[f32]), f: F, idx: &[usize], scale: f32) -> Vec<f32>
    where
        F: Fn(usize, &[f32], &[f32]) -> Vec<f32> + Sync,
    {
        let g = self.g();
        let n = g.hands[p].len();
        let parts: Vec<Vec<f32>> = pmap(idx.len(), |j| {
                let i = idx[j];
                let bit = 1u64 << c.cards[i];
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
                let mut acc = v.clone();
                for &(k, _, pair) in &c.iso {
                    if k as usize == i {
                        let pm = &g.perm[p][pair as usize];
                        for h in 0..n {
                            acc[h] += v[pm[h] as usize];
                        }
                    }
                }
                acc
            });
        let mut out = vec![0f32; n];
        for v in parts {
            for h in 0..n {
                out[h] += v[h];
            }
        }
        let inv = scale / c.denom;
        out.iter_mut().for_each(|x| *x *= inv);
        out
    }

    fn cfr(&self, node: &mut Node, p: usize, trav_reach: &[f32], opp_reach: &[f32], d: &Discount) -> Vec<f32> {
        match node {
            Node::Fold { .. } | Node::Showdown { .. } => self.terminal(node, p, opp_reach),
            Node::Chance(c) => {
                let children = ChildPtrs(c.children.as_mut_ptr());
                let ctx = *self;
                let n_c = c.cards.len();
                let k = self.g().chance_sample;
                let (idx, scale): (Vec<usize>, f32) = if k > 0 && k < n_c {
                    // 반복 번호와 노드 주소로 씨앗을 정해 스레드마다 따로 뽑는다 (부분 피셔-예이츠)
                    let mut r = splitmix(((self.g().iterations as u64) << 1 | p as u64) ^ (c as *const _ as u64));
                    let mut v: Vec<usize> = (0..n_c).collect();
                    for j in 0..k {
                        r = splitmix(r);
                        let t = j + (r % (n_c - j) as u64) as usize;
                        v.swap(j, t);
                    }
                    v.truncate(k);
                    (v, n_c as f32 / k as f32)
                } else {
                    ((0..n_c).collect(), 1.0)
                };
                self.chance_on(c, p, (trav_reach, opp_reach), move |i, tr, or| {
                    // SAFETY: 카드마다 서로 다른 자식 노드
                    let child = unsafe { &mut *children.get(i) };
                    ctx.cfr(child, p, tr, or, d)
                }, &idx, scale)
            }
            Node::Action(a) => {
                let n_a = a.actions.len();
                let n_h = self.g().hands[a.player].len();
                let strat = regret_match(&a.regrets, n_a, n_h);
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
                    let regrets = &mut a.regrets;
                    let mut ss = a.strat_sum.get();
                    for ai in 0..n_a {
                        let (rs, va) = (&mut regrets[ai * n_h..(ai + 1) * n_h], &vals[ai]);
                        let (sr, st) = (&mut ss[ai * n_h..(ai + 1) * n_h], &strat[ai * n_h..(ai + 1) * n_h]);
                        for h in 0..n_h {
                            let r = rs[h];
                            rs[h] = r * if r > 0.0 { d.pos } else { d.neg } + va[h] - node_v[h];
                            sr[h] = sr[h] * d.strat + trav_reach[h] * st[h];
                        }
                    }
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
                self.chance(c, p, (&dummy, opp_reach), |i, _, or| {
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
            Node::Chance(c) => self.chance(c, p, (my_reach, opp_reach), |i, mr, or| {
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
