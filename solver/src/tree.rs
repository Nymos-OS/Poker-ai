//! 포스트플랍 게임 트리.
//!
//! 플레이어 0 = OOP (먼저 액션), 1 = IP. 시작 시점엔 두 사람이 팟을 반씩 냈다고 본다.

use crate::cards::Card;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BetSizes {
    /// 베팅 크기 (팟 대비 비율). 예: [0.33, 0.75]
    pub bet: Vec<f32>,
    /// 레이즈 크기 (콜한 뒤 팟 대비 비율). 예: [1.0]
    pub raise: Vec<f32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TreeConfig {
    /// 시작 팟
    pub pot: f32,
    /// 시작 시점 유효 스택 (각자 남은 칩)
    pub stack: f32,
    /// 스트리트별 베팅 크기: [플랍, 턴, 리버]
    pub sizes: [BetSizes; 3],
    /// 한 스트리트에서 베팅+레이즈 최대 횟수
    #[serde(default = "default_max_raises")]
    pub max_raises: u32,
    /// 남은 스택의 이 비율 이상 베팅이면 올인으로 합친다
    #[serde(default = "default_allin_threshold")]
    pub allin_threshold: f32,
    /// true면 후회값/전략 합을 16비트로 저장 (메모리 절반)
    #[serde(default)]
    pub compress: bool,
}

fn default_max_raises() -> u32 {
    3
}
fn default_allin_threshold() -> f32 {
    0.67
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Action {
    Fold,
    Check,
    Call,
    /// 이번 스트리트 베팅액(목표)
    Bet(f32),
    Raise(f32),
    AllIn(f32),
}

impl Action {
    pub fn label(&self, pot_before: f32) -> String {
        let pct = |x: f32| (x / pot_before * 100.0).round();
        match *self {
            Action::Fold => "폴드".into(),
            Action::Check => "체크".into(),
            Action::Call => "콜".into(),
            Action::Bet(x) => format!("베팅 {x:.1} ({}%)", pct(x)),
            Action::Raise(x) => format!("레이즈 {x:.1}"),
            Action::AllIn(x) => format!("올인 {x:.1}"),
        }
    }
}

pub struct ActionNode {
    pub player: usize,
    pub pot: f32,
    pub actions: Vec<Action>,
    pub children: Vec<Node>,
    /// [action * n_hands + hand]
    pub regrets: Store,
    pub strat_sum: Store,
}

/// 후회값/전략 합 저장소. 압축 모드면 노드마다 배율 하나 + 16비트 정수로 저장한다.
pub enum Store {
    F32(Vec<f32>),
    /// 부호 있는 값 (후회값): v = q * scale
    I16 { q: Vec<i16>, scale: f32 },
    /// 0 이상 값 (전략 합): v = q * scale
    U16 { q: Vec<u16>, scale: f32 },
}

thread_local! {
    static RNG: std::cell::Cell<u64> = const { std::cell::Cell::new(0x9E37_79B9_7F4A_7C15) };
}
fn rng_next() -> u64 {
    RNG.with(|c| c.get())
}
fn rng_store(r: u64) {
    RNG.with(|c| c.set(r));
}

impl Store {
    pub fn new(n: usize, compress: bool, signed: bool) -> Self {
        match (compress, signed) {
            (false, _) => Store::F32(vec![0.0; n]),
            (true, true) => Store::I16 { q: vec![0; n], scale: 0.0 },
            (true, false) => Store::U16 { q: vec![0; n], scale: 0.0 },
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Store::F32(v) => v.len(),
            Store::I16 { q, .. } => q.len(),
            Store::U16 { q, .. } => q.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn bytes(&self) -> usize {
        match self {
            Store::F32(v) => v.len() * 4,
            Store::I16 { q, .. } => q.len() * 2,
            Store::U16 { q, .. } => q.len() * 2,
        }
    }
    /// f32 값으로 풀어서 out에 쓴다
    pub fn load_into(&self, out: &mut Vec<f32>) {
        out.clear();
        match self {
            Store::F32(v) => out.extend_from_slice(v),
            Store::I16 { q, scale } => out.extend(q.iter().map(|&x| x as f32 * scale)),
            Store::U16 { q, scale } => out.extend(q.iter().map(|&x| x as f32 * scale)),
        }
    }
    pub fn get(&self) -> Vec<f32> {
        let mut v = Vec::with_capacity(self.len());
        self.load_into(&mut v);
        v
    }
    pub fn set(&mut self, v: &[f32]) {
        match self {
            Store::F32(d) => d.copy_from_slice(v),
            Store::I16 { q, scale } => {
                let m = v.iter().fold(0f32, |m, &x| m.max(x.abs()));
                *scale = m / i16::MAX as f32;
                let inv = if m > 0.0 { i16::MAX as f32 / m } else { 0.0 };
                for (d, &x) in q.iter_mut().zip(v) {
                    *d = { let y = x * inv; (y + 0.5f32.copysign(y)) as i16 };
                }
            }
            Store::U16 { q, scale } => {
                let m = v.iter().fold(0f32, |m, &x| m.max(x));
                *scale = m / u16::MAX as f32;
                let inv = if m > 0.0 { u16::MAX as f32 / m } else { 0.0 };
                // 확률적 반올림: 반복마다 더해지는 작은 값이 반올림에 묻혀 사라지지 않게 (기댓값은 정확)
                let mut r = rng_next();
                for (d, &x) in q.iter_mut().zip(v) {
                    r ^= r << 13;
                    r ^= r >> 7;
                    r ^= r << 17;
                    let u = (r >> 40) as f32 * (1.0 / (1u64 << 24) as f32);
                    *d = (x.max(0.0) * inv + u).min(u16::MAX as f32) as u16;
                }
                rng_store(r);
            }
        }
    }
}

pub struct ChanceNode {
    /// 실제로 계산하는 카드 (자식 하나당 한 장)
    pub cards: Vec<Card>,
    pub children: Vec<Node>,
    /// 무늬만 바꾸면 같은 카드: (대표 자식 인덱스, 카드, 바꾸는 무늬 쌍 a*4+b)
    pub iso: Vec<(u16, Card, u8)>,
    /// 모든 카드를 나눠 줄 확률의 분모 (남은 덱 - 양쪽 핸드 4장)
    pub denom: f32,
}

pub enum Node {
    Action(ActionNode),
    Chance(ChanceNode),
    Fold { folder: usize, committed: [f32; 2] },
    Showdown { committed: [f32; 2], board_mask: u64 },
}

#[derive(Clone)]
struct St {
    board: Vec<Card>,
    committed: [f32; 2],
    street_bet: [f32; 2],
    to_act: usize,
    acted: u32,
    raises: u32,
    last_raise: f32,
}

pub struct Builder<'a> {
    cfg: &'a TreeConfig,
    /// swaps[a][b]: 무늬 a,b를 바꿔도 두 레인지가 그대로인지
    swaps: [[bool; 4]; 4],
    total: f32,
    n_hands: [usize; 2],
    pub action_nodes: usize,
}

const EPS: f32 = 1e-4;

impl<'a> Builder<'a> {
    pub fn new(cfg: &'a TreeConfig, n_hands: [usize; 2]) -> Self {
        Self { cfg, swaps: [[false; 4]; 4], total: cfg.pot / 2.0 + cfg.stack, n_hands, action_nodes: 0 }
    }

    /// 무늬 대칭 쓰기 (레인지가 그 무늬 쌍에 대칭일 때만 true로)
    pub fn with_swaps(mut self, swaps: [[bool; 4]; 4]) -> Self {
        self.swaps = swaps;
        self
    }

    pub fn build(&mut self, board: &[Card]) -> Node {
        let half = self.cfg.pot / 2.0;
        let st = St {
            board: board.to_vec(),
            committed: [half, half],
            street_bet: [0.0, 0.0],
            to_act: 0,
            acted: 0,
            raises: 0,
            last_raise: 0.0,
        };
        self.node(st)
    }

    fn street(st: &St) -> usize {
        st.board.len() - 3
    }

    fn remaining(&self, st: &St, p: usize) -> f32 {
        self.total - st.committed[p]
    }

    fn legal(&self, st: &St) -> Vec<Action> {
        let p = st.to_act;
        let o = 1 - p;
        let to_call = st.street_bet[o] - st.street_bet[p];
        let rem = self.remaining(st, p);
        let pot = st.committed[0] + st.committed[1];
        let sizes = &self.cfg.sizes[Self::street(st)];
        let max_to = st.street_bet[p] + rem;
        let mut acts = Vec::new();
        let push_size = |acts: &mut Vec<Action>, target: f32, is_bet: bool| {
            let add = target - st.street_bet[p];
            if add >= rem * self.cfg.allin_threshold || target >= max_to - EPS {
                return; // 올인으로 합침
            }
            let exists = acts.iter().any(|a| match *a {
                Action::Bet(x) | Action::Raise(x) => (x - target).abs() < 0.05,
                _ => false,
            });
            if !exists {
                acts.push(if is_bet { Action::Bet(target) } else { Action::Raise(target) });
            }
        };
        if to_call <= EPS {
            acts.push(Action::Check);
            if rem > EPS && st.raises < self.cfg.max_raises {
                for &f in &sizes.bet {
                    push_size(&mut acts, (f * pot).max(1.0), true);
                }
                acts.push(Action::AllIn(max_to));
            }
        } else {
            acts.push(Action::Fold);
            acts.push(Action::Call);
            let opp_rem = self.remaining(st, o);
            if rem > to_call + EPS && opp_rem > EPS && st.raises < self.cfg.max_raises {
                for &f in &sizes.raise {
                    let inc = (f * (pot + to_call)).max(st.last_raise).max(to_call);
                    push_size(&mut acts, st.street_bet[o] + inc, false);
                }
                acts.push(Action::AllIn(max_to));
            }
        }
        acts
    }

    fn node(&mut self, st: St) -> Node {
        let actions = self.legal(&st);
        let p = st.to_act;
        let children = actions.iter().map(|&a| self.apply(&st, a)).collect();
        let n = actions.len() * self.n_hands[p];
        self.action_nodes += 1;
        Node::Action(ActionNode {
            player: p,
            pot: st.committed[0] + st.committed[1],
            actions,
            children,
            regrets: Store::new(n, self.cfg.compress, true),
            strat_sum: Store::new(n, self.cfg.compress, false),
        })
    }

    fn apply(&mut self, st: &St, a: Action) -> Node {
        let p = st.to_act;
        let o = 1 - p;
        let mut s = st.clone();
        match a {
            Action::Fold => Node::Fold { folder: p, committed: st.committed },
            Action::Check => {
                s.acted += 1;
                s.to_act = o;
                if st.acted >= 1 { self.next_street(s) } else { self.node(s) }
            }
            Action::Call => {
                let amt = (st.street_bet[o] - st.street_bet[p]).min(self.remaining(st, p));
                s.committed[p] += amt;
                s.street_bet[p] += amt;
                self.next_street(s)
            }
            Action::Bet(t) | Action::Raise(t) | Action::AllIn(t) => {
                let add = t - st.street_bet[p];
                s.committed[p] += add;
                s.street_bet[p] = t;
                s.last_raise = s.last_raise.max(t - st.street_bet[o]);
                s.raises += 1;
                s.acted += 1;
                s.to_act = o;
                self.node(s)
            }
        }
    }

    fn next_street(&mut self, mut s: St) -> Node {
        let allin = self.remaining(&s, 0) <= EPS || self.remaining(&s, 1) <= EPS;
        if s.board.len() == 5 {
            return Node::Showdown { committed: s.committed, board_mask: crate::cards::mask_of(&s.board) };
        }
        let used = crate::cards::mask_of(&s.board);
        let cards: Vec<Card> = (0..52u8).filter(|c| used & (1u64 << c) == 0).collect();
        let denom = (cards.len() - 4) as f32;
        s.street_bet = [0.0, 0.0];
        s.to_act = 0;
        s.acted = 0;
        s.raises = 0;
        s.last_raise = 0.0;
        // 보드를 그대로 두는 무늬 쌍
        let swap_card = |c: Card, a: u8, b: u8| -> Card {
            let su = c % 4;
            if su == a { c - a + b } else if su == b { c - b + a } else { c }
        };
        let mut ok = [[false; 4]; 4];
        for a in 0..4u8 {
            for b in a + 1..4u8 {
                ok[a as usize][b as usize] = self.swaps[a as usize][b as usize]
                    && crate::cards::mask_of(&s.board.iter().map(|&c| swap_card(c, a, b)).collect::<Vec<_>>()) == used;
            }
        }
        let mut reps: Vec<Card> = Vec::new();
        let mut iso: Vec<(u16, Card, u8)> = Vec::new();
        let mut rep_of = std::collections::HashMap::new();
        for &c in &cards {
            let su = c % 4;
            match (0..su).find(|&a| ok[a as usize][su as usize]) {
                Some(a) => iso.push((0, c, a * 4 + su)),
                None => {
                    rep_of.insert(c, reps.len() as u16);
                    reps.push(c);
                }
            }
        }
        for e in iso.iter_mut() {
            let (a, b) = (e.2 / 4, e.2 % 4);
            e.0 = rep_of[&swap_card(e.1, a, b)];
        }
        let children = reps
            .iter()
            .map(|&c| {
                let mut ns = s.clone();
                ns.board.push(c);
                if allin { self.next_street(ns) } else { self.node(ns) }
            })
            .collect();
        Node::Chance(ChanceNode { cards: reps, children, iso, denom })
    }
}

/// 트리에 등장하는 모든 리버 보드 (쇼다운 강도 미리 계산용)
pub fn collect_river_boards(node: &Node, out: &mut std::collections::HashSet<u64>) {
    match node {
        Node::Action(a) => a.children.iter().for_each(|c| collect_river_boards(c, out)),
        Node::Chance(c) => c.children.iter().for_each(|c| collect_river_boards(c, out)),
        Node::Showdown { board_mask, .. } => {
            out.insert(*board_mask);
        }
        Node::Fold { .. } => {}
    }
}
