//! 대회용 헤즈업 노리밋 홀덤 봇 엔진.
//!
//! - 프리플랍: MCCFR로 학습한 헤즈업 AI(블루프린트) 전략을 따른다. 상대 베팅 크기는 가장 가까운 학습 크기로 바꿔 읽는다.
//! - 플랍: 블루프린트 전략 (트리로 못 옮기는 상황이면 실시간 풀이).
//! - 턴/리버 (그리고 블루프린트를 못 쓰는 플랍): 각 스트리트가 시작될 때 지금까지의 액션으로 좁힌 두 사람의 레인지로 그 자리에서 솔버를 돌린다.
//!   같은 스트리트 안의 다음 결정에서는 그 풀이를 이어서 더 돌려 정확도를 올린다.
//!
//! 입력/출력 단위는 칩(사이트 그대로). 안에서는 BB 단위로 바꿔 계산한다.
use crate::cards::{card_str, parse_cards, Card};
use crate::holdem::{self, Rng, Trainer, ALLIN, CALL, FOLD, HALF, POT};
use crate::solver::{average_strategy, Game};
use crate::tree::{Action, BetSizes, Node, StartState, TreeConfig};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};

// ------------------------------------------------------------------ 입출력

/// 한 번의 액션. to = 이 액션 뒤 그 플레이어의 이번 스트리트 총 베팅액 (bet/raise일 때)
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Act {
    pub kind: String,
    #[serde(default)]
    pub to: f64,
}

impl Act {
    pub fn new(kind: &str, to: f64) -> Self {
        Self { kind: kind.into(), to }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct Request {
    /// 내 카드 "AsKd"
    pub hole: String,
    /// 지금까지 깔린 보드 "Ks7d2c" (프리플랍이면 빈 문자열)
    #[serde(default)]
    pub board: String,
    pub sb: f64,
    pub bb: f64,
    /// 핸드 시작(블라인드 내기 전) 스택. [버튼(SB), BB]
    pub stacks: [f64; 2],
    /// 내 자리: 0 = 버튼(SB), 1 = BB
    pub me: usize,
    /// 이번 핸드에서 지금까지 나온 액션 (블라인드 제외, 순서대로)
    #[serde(default)]
    pub actions: Vec<Act>,
    /// 같은 핸드의 결정끼리 계산을 이어 쓰기 위한 id (없으면 카드와 액션으로 만든다)
    #[serde(default)]
    pub hand_id: Option<String>,
    /// 이번 결정에 쓸 수 있는 시간 (없으면 설정값)
    #[serde(default)]
    pub time_ms: Option<u64>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Reply {
    /// fold / check / call / raise (bet 포함) / allin
    pub kind: String,
    /// raise/allin일 때 이번 스트리트 총 베팅액 (칩)
    pub to: f64,
    /// 사람이 읽는 설명 (로그용)
    pub info: String,
}

// ------------------------------------------------------------------ 설정

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct StreetPlan {
    /// 이 스트리트에서 새로 풀 때 쓰는 베팅 크기 [플랍, 턴, 리버]
    pub sizes: [BetSizes; 3],
    pub max_raises: u32,
    /// 스트리트 첫 결정에서 풀이에 쓸 시간 (ms)
    pub solve_ms: u64,
    /// 베팅을 마주했을 때 그 자리에서 다시 푸는 트리의 크기. 있으면 상대 베팅에 늘 다시 푼다.
    /// (처음 트리는 레이즈 크기 없이 가볍게 → 반복을 많이 돌리고, 레이즈는 실제로 필요할 때만 넣는다)
    #[serde(default)]
    pub resolve: Option<[BetSizes; 3]>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub flop: StreetPlan,
    pub turn: StreetPlan,
    pub river: StreetPlan,
    /// 같은 스트리트 다음 결정에서 이어 돌릴 시간 (ms)
    pub refine_ms: u64,
    /// 이 비율보다 작은 확률의 액션은 버리고 고른다 (실수 줄이기)
    pub purify: f32,
    /// 이보다 비중이 작은 상대 핸드는 레인지에서 뺀다 (속도)
    pub min_weight: f32,
    /// 요청에 time_ms가 있으면 그중 이 비율만 쓴다
    pub time_share: f64,
    /// 상대 베팅 크기가 트리 크기와 이 배율 넘게 다르면 그 자리에서 다시 푼다
    pub resolve_dev: f64,
    /// 동시에 메모리에 두는 풀이 트리 수 (여러 테이블을 동시에 치면 늘린다)
    pub max_cached_solves: usize,
    /// 풀이 시간 배율 (0.25면 모든 스트리트 풀이 시간을 1/4로)
    pub time_scale: f64,
    /// 플랍은 블루프린트로 치고 턴부터 실시간으로 푼다 (리브라투스 방식)
    pub flop_blueprint: bool,
    /// 상대 액션 확률의 하한 (레인지 좁힐 때)
    pub range_floor: f32,
    /// 이 스트리트까지 블루프린트로 친다 (비교 시험용. 3이면 실시간 풀이 없이 블루프린트만)
    pub blueprint_through: usize,
    /// 블루프린트(프리플랍·플랍) 액션 중 이 확률 아래는 고르지 않는다
    pub bp_purify: f32,
    /// 리버에서 상대 레이즈 레인지를 얼마나 밸류 쪽으로 볼지 (1 = 균형 그대로)
    pub river_raise_sharpen: f32,
}

fn sz(bet: &[f32], raise: &[f32]) -> BetSizes {
    BetSizes { bet: bet.to_vec(), raise: raise.to_vec() }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            flop: StreetPlan {
                sizes: [sz(&[0.33, 0.75], &[]), sz(&[0.75], &[]), sz(&[0.75], &[])],
                max_raises: 2,
                solve_ms: 25_000,
                resolve: None,
            },
            // 턴 시험 (넓은 레인지 500/450): 레이즈 크기를 넣으면 반복당 5배 느림. 빼면 100회 6.8초에 1.6%
            turn: StreetPlan {
                sizes: [sz(&[0.75], &[]), sz(&[0.5, 1.0], &[]), sz(&[0.5, 1.0], &[])],
                max_raises: 2,
                solve_ms: 8_000,
                resolve: Some([sz(&[0.75], &[]), sz(&[0.5, 1.0], &[0.6]), sz(&[0.5, 1.0], &[])]),
            },
            river: StreetPlan {
                sizes: [sz(&[0.75], &[]), sz(&[0.75], &[]), sz(&[0.33, 0.75, 1.25], &[0.6])],
                max_raises: 3,
                solve_ms: 3_000,
                // 베팅을 마주하면 다시 푼다 (상대 레이즈 레인지를 밸류 쪽으로 기울이려고)
                resolve: Some([sz(&[0.75], &[]), sz(&[0.75], &[]), sz(&[0.33, 0.75, 1.25], &[0.6])]),
            },
            refine_ms: 2_000,
            purify: 0.05,
            min_weight: 0.002,
            time_share: 0.6,
            resolve_dev: 1.3,
            max_cached_solves: 1,
            time_scale: 1.0,
            flop_blueprint: true,
            range_floor: 0.01,
            blueprint_through: 1,
            bp_purify: 0.12,
            river_raise_sharpen: 2.0,
        }
    }
}

// ------------------------------------------------------------------ 실제 게임 상태 (칩)

#[derive(Clone, Debug)]
pub struct Real {
    pub stack: [f64; 2],
    pub committed: [f64; 2],
    pub street_bet: [f64; 2],
    pub street: usize,
    pub to_act: usize,
    pub acted: u32,
    pub last_raise: f64,
    pub folded: i32,
    pub bb: f64,
    /// 스트리트별 (플레이어, 정규화된 액션)
    pub hist: [Vec<(usize, Act)>; 4],
    /// 각 스트리트가 시작될 때 두 자리의 총 투입액
    pub starts: [[f64; 2]; 4],
}

const EPS: f64 = 1e-6;

impl Real {
    pub fn new(sb: f64, bb: f64, stacks: [f64; 2]) -> Self {
        let c = [sb.min(stacks[0]), bb.min(stacks[1])];
        Self {
            stack: stacks,
            committed: c,
            street_bet: c,
            street: 0,
            to_act: 0,
            acted: 0,
            last_raise: bb,
            folded: -1,
            bb,
            hist: Default::default(),
            starts: [c; 4],
        }
    }
    pub fn remaining(&self, p: usize) -> f64 {
        self.stack[p] - self.committed[p]
    }
    pub fn to_call(&self) -> f64 {
        let p = self.to_act;
        (self.street_bet[1 - p] - self.street_bet[p]).max(0.0)
    }
    pub fn pot(&self) -> f64 {
        self.committed[0] + self.committed[1]
    }
    pub fn is_over(&self) -> bool {
        self.folded >= 0 || self.street >= 4
    }
    /// 다음 액션의 최소/최대 레이즈 목표액
    pub fn raise_bounds(&self) -> (f64, f64) {
        let p = self.to_act;
        let max_to = self.street_bet[p] + self.remaining(p);
        let min_to = self.street_bet[1 - p] + self.last_raise.max(self.bb);
        (min_to.min(max_to), max_to)
    }
    pub fn can_raise(&self) -> bool {
        let p = self.to_act;
        self.remaining(p) > self.to_call() + EPS && self.remaining(1 - p) > EPS
    }

    pub fn apply(&mut self, a: &Act) -> Result<(), String> {
        if self.is_over() {
            return Err("이미 끝난 핸드에 액션".into());
        }
        let p = self.to_act;
        let o = 1 - p;
        let kind = a.kind.to_ascii_lowercase();
        let mut norm = Act::new(&kind, 0.0);
        let amt;
        let mut closes = false;
        match kind.as_str() {
            "fold" => {
                if self.to_call() <= EPS {
                    // 체크할 수 있는데 폴드하면 체크로 본다
                    return self.apply(&Act::new("check", 0.0));
                }
                self.folded = p as i32;
                self.hist[self.street].push((p, norm));
                return Ok(());
            }
            "check" | "call" => {
                amt = self.to_call().min(self.remaining(p));
                norm.kind = if amt > EPS { "call".into() } else { "check".into() };
                closes = true;
            }
            "bet" | "raise" | "allin" => {
                let max_to = self.street_bet[p] + self.remaining(p);
                let target = if kind == "allin" { max_to } else { a.to.min(max_to) };
                if target <= self.street_bet[o] + EPS {
                    // 레이즈라면서 콜 금액 이하면 콜로 본다
                    return self.apply(&Act::new("call", 0.0));
                }
                amt = target - self.street_bet[p];
                let inc = target - self.street_bet[o];
                self.last_raise = self.last_raise.max(inc);
                norm.kind = if (target - max_to).abs() < EPS { "allin".into() } else { "raise".into() };
                norm.to = target;
            }
            k => return Err(format!("알 수 없는 액션: {k}")),
        }
        self.committed[p] += amt;
        self.street_bet[p] += amt;
        if norm.kind == "call" || norm.kind == "check" {
            norm.to = self.street_bet[p];
        }
        self.hist[self.street].push((p, norm));
        self.to_act = o;
        self.acted += 1;
        let equal = (self.street_bet[0] - self.street_bet[1]).abs() < EPS;
        let allin = self.remaining(0) <= EPS || self.remaining(1) <= EPS;
        if closes && ((self.acted >= 2 && equal) || allin) {
            if allin || self.street == 3 {
                self.street = 4;
            } else {
                self.street += 1;
                self.starts[self.street] = self.committed;
                self.street_bet = [0.0, 0.0];
                self.to_act = 1;
                self.acted = 0;
                self.last_raise = self.bb;
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ 크기 변환

/// 의사 조화 매핑 (Ganzfried & Sandholm 2013): 실제 크기 x를 두 후보 a < x < b 중 하나로.
/// 크기는 팟 대비 비율. a를 고를 확률을 돌려준다.
fn harmonic_a(a: f64, b: f64, x: f64) -> f64 {
    if b - a < 1e-9 {
        return 1.0;
    }
    ((b - x) * (1.0 + a) / ((b - a) * (1.0 + x))).clamp(0.0, 1.0)
}

/// 후보 비율들 중 x에 해당하는 인덱스 (결정적으로: 확률 0.5 기준)
fn map_size(cands: &[f64], x: f64) -> Option<usize> {
    if cands.is_empty() {
        return None;
    }
    let mut idx: Vec<usize> = (0..cands.len()).collect();
    idx.sort_by(|&i, &j| cands[i].partial_cmp(&cands[j]).unwrap());
    if x <= cands[idx[0]] {
        return Some(idx[0]);
    }
    for w in idx.windows(2) {
        let (a, b) = (cands[w[0]], cands[w[1]]);
        if x <= b {
            return Some(if harmonic_a(a, b, x) >= 0.5 { w[0] } else { w[1] });
        }
    }
    Some(*idx.last().unwrap())
}

// ------------------------------------------------------------------ 카드 도우미

fn all_combos(excluded: u64) -> Vec<(Card, Card)> {
    let mut v = Vec::with_capacity(1326);
    for a in 0..52u8 {
        for b in 0..a {
            if excluded & (1u64 << a) == 0 && excluded & (1u64 << b) == 0 {
                v.push((a, b));
            }
        }
    }
    v
}

fn mask(cards: &[Card]) -> u64 {
    cards.iter().fold(0u64, |m, &c| m | (1u64 << c))
}

fn ordered(a: Card, b: Card) -> (Card, Card) {
    if a > b { (a, b) } else { (b, a) }
}

// ------------------------------------------------------------------ 엔진

/// 한 핸드의 스트리트 풀이 캐시
struct StreetSolve {
    street: usize,
    game: Game,
    /// 이 풀이의 시작점까지 이미 지나간 이번 스트리트 액션 수 (중간에서 다시 풀면 0보다 큼)
    prefix: usize,
}

struct HandCache {
    solve: Option<StreetSolve>,
    /// 스트리트 시작 시점 레인지 [OOP(BB), IP(버튼)] (BB 기준 솔버 좌석)
    ranges: HashMap<usize, [Vec<(Card, Card, f32)>; 2]>,
    last_used: Instant,
}

pub struct Engine {
    pub cfg: Config,
    blueprint: Option<Trainer>,
    cache: HashMap<String, HandCache>,
    rng: Rng,
    /// 다른 스택 깊이용 블루프린트들. 핸드마다 유효 스택에 가장 가까운 것을 blueprint 자리로 바꿔 쓴다
    pool: Vec<Trainer>,
}

/// 솔버 좌석: 포스트플랍에선 BB(자리 1)가 OOP(0), 버튼(자리 0)이 IP(1)
fn solver_seat(seat: usize) -> usize {
    1 - seat
}

impl Engine {
    pub fn new(cfg: Config, blueprint: Option<Trainer>, seed: u64) -> Self {
        Self { cfg, blueprint, cache: HashMap::new(), rng: Rng::new(seed), pool: Vec::new() }
    }

    /// 여러 스택 깊이의 블루프린트를 같이 쓴다 (예: 100BB, 200BB)
    pub fn with_pool(cfg: Config, mut bps: Vec<Trainer>, seed: u64) -> Self {
        let first = if bps.is_empty() { None } else { Some(bps.remove(0)) };
        let mut e = Self::new(cfg, first, seed);
        e.pool = bps;
        e
    }

    fn pick_blueprint(&mut self, eff_bb: f64) {
        let depth = |t: &Trainer| t.stack as f64 / holdem::BIG_BLIND as f64;
        let cur = self.blueprint.as_ref().map(|t| (depth(t) - eff_bb).abs()).unwrap_or(f64::INFINITY);
        let best = self.pool.iter().enumerate().map(|(i, t)| (i, (depth(t) - eff_bb).abs())).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, d)) = best {
            if d < cur {
                match self.blueprint.take() {
                    Some(old) => self.blueprint = Some(std::mem::replace(&mut self.pool[i], old)),
                    None => self.blueprint = Some(self.pool.remove(i)),
                }
            }
        }
    }

    pub fn decide(&mut self, req: &Request) -> Result<Reply, String> {
        self.pick_blueprint(req.stacks[0].min(req.stacks[1]) / req.bb);
        let hole = parse_cards(&req.hole)?;
        if hole.len() != 2 {
            return Err("hole은 카드 2장".into());
        }
        let board = parse_cards(&req.board)?;
        let mut st = Real::new(req.sb, req.bb, req.stacks);
        for a in &req.actions {
            st.apply(a)?;
        }
        if st.is_over() {
            return Err("핸드가 이미 끝남".into());
        }
        if st.to_act != req.me {
            return Err(format!("지금은 내 차례가 아님 (차례: {})", st.to_act));
        }
        let need = [0, 3, 4, 5][st.street];
        if board.len() < need {
            return Err(format!("보드 카드가 부족함 ({}장, 필요 {need}장)", board.len()));
        }
        let board = board[..need].to_vec();
        let id = req.hand_id.clone().unwrap_or_else(|| {
            format!("{}|{:?}|{}|{:?}", req.hole, req.stacks, req.me, req.actions.iter().take(st.hist[0].len()).collect::<Vec<_>>())
        });
        // 캐시 정리: 풀이 트리는 수 GB까지 커서 최근 핸드 몇 개만 남긴다
        if !self.cache.contains_key(&id) {
            let mut ages: Vec<(Instant, String)> = self.cache.iter().filter(|(_, h)| h.solve.is_some()).map(|(k, h)| (h.last_used, k.clone())).collect();
            ages.sort();
            let keep = self.cfg.max_cached_solves.saturating_sub(1);
            for (_, k) in ages.iter().take(ages.len().saturating_sub(keep)) {
                self.cache.get_mut(k).unwrap().solve = None;
            }
            if self.cache.len() > 64 {
                let cut = Instant::now() - Duration::from_secs(600);
                self.cache.retain(|_, h| h.last_used > cut);
            }
        }
        let budget = req.time_ms.map(|t| (t as f64 * self.cfg.time_share) as u64);
        let reply = if st.street == 0 {
            self.preflop(&st, [hole[0], hole[1]], req.me)
        } else {
            let h2 = [hole[0], hole[1]];
            match self.flop_blueprint(&st, h2, &board, req.me) {
                Some(r) => r,
                None => self.postflop(&id, &st, h2, &board, req.me, budget),
            }
        };
        Ok(self.legalize(&st, reply))
    }

    /// 사이트에 보내기 전 최종 점검 (최소 레이즈, 스택 한도)
    fn legalize(&self, st: &Real, mut r: Reply) -> Reply {
        let to_call = st.to_call();
        match r.kind.as_str() {
            "fold" if to_call <= EPS => r.kind = "check".into(),
            "check" if to_call > EPS => r.kind = "call".into(),
            "call" if to_call <= EPS => r.kind = "check".into(),
            "raise" | "allin" => {
                if !st.can_raise() {
                    r.kind = if to_call > EPS { "call".into() } else { "check".into() };
                    r.to = 0.0;
                } else {
                    let (lo, hi) = st.raise_bounds();
                    let mut t = if r.kind == "allin" { hi } else { r.to.clamp(lo, hi) };
                    // 거의 올인이면 올인
                    if hi - t < 0.15 * (hi - st.street_bet[1 - st.to_act]) {
                        t = hi;
                    }
                    r.to = (t * 100.0).round() / 100.0;
                    r.kind = if (r.to - hi).abs() < 0.005 { "allin".into() } else { "raise".into() };
                }
            }
            _ => {}
        }
        if r.kind != "raise" && r.kind != "allin" {
            r.to = 0.0;
        }
        r
    }

    // ---------------------------------------------------------- 프리플랍

    /// 실제 프리플랍 액션들을 블루프린트(100BB, 블라인드 1/2) 상태로 따라간다.
    /// 성공하면 (추상 상태, 각 결정의 (자리, 정보 키 기록, 고른 인덱스, 액션 수))
    /// 실제 액션을 블루프린트 게임 트리로 옮긴다 (upto 스트리트까지).
    /// steps: (자리, 스트리트, 그때 히스토리, 고른 액션 인덱스, 액션 수)
    fn bp_path(&self, st: &Real, upto: usize) -> Option<(holdem::State, Vec<(usize, usize, String, usize, usize)>)> {
        let bp = self.blueprint.as_ref()?;
        let deck: Vec<Card> = (0..52).collect();
        let mut s = holdem::State::new_hand(&deck, bp.stack);
        let scale = holdem::BIG_BLIND as f64 / st.bb;
        let mut steps = Vec::new();
        for street in 0..=upto.min(3) {
            for (p, a) in &st.hist[street] {
                if s.is_terminal() || s.street != street || s.to_act != *p {
                    return None;
                }
                let legal = s.legal_actions();
                let pick = match a.kind.as_str() {
                    "fold" => FOLD,
                    "check" | "call" => CALL,
                    _ => {
                        let raises: Vec<u8> = legal.iter().copied().filter(|&x| x == HALF || x == POT || x == ALLIN).collect();
                        if raises.is_empty() {
                            CALL
                        } else if a.kind == "allin" && legal.contains(&ALLIN) {
                            ALLIN
                        } else {
                            let base = s.pot() + s.to_call();
                            let opp = s.street_bet[1 - s.to_act];
                            let frac = |to: f64| (to - opp as f64) / base as f64;
                            let cands: Vec<f64> = raises.iter().map(|&x| frac(s.raise_to(x) as f64)).collect();
                            let x = frac(a.to * scale);
                            raises[map_size(&cands, x)?]
                        }
                    }
                };
                let idx = legal.iter().position(|&x| x == pick)?;
                steps.push((*p, street, s.history.clone(), idx, legal.len()));
                s = s.apply(pick);
            }
        }
        Some((s, steps))
    }

    /// 블루프린트 상황 구분 (플랍 이후는 승률 몬테카를로라서 samples가 많을수록 안정)
    fn bp_bucket(&mut self, hole: [Card; 2], board: &[Card], samples: usize) -> String {
        let v = self.blueprint.as_ref().map(|b| b.abstraction).unwrap_or(1);
        holdem::bucket_v(v, hole, board, samples, &mut self.rng)
    }

    /// 플랍을 블루프린트로 친다. 블루프린트 트리로 못 옮기면 None (실시간 풀이로 넘어감)
    fn flop_blueprint(&mut self, st: &Real, hole: [Card; 2], board: &[Card], me: usize) -> Option<Reply> {
        let street = st.street;
        let allowed = if street == 1 { self.cfg.flop_blueprint } else { street <= self.cfg.blueprint_through };
        if !allowed {
            return None;
        }
        let (s, _) = self.bp_path(st, street)?;
        if s.is_terminal() || s.street != street || s.to_act != me {
            return None;
        }
        let legal = s.legal_actions();
        let nb = [0, 3, 4, 5][street];
        let b = self.bp_bucket(hole, &board[..nb], 600);
        let key = format!("{b}|{}", s.history);
        let strat = self.blueprint.as_ref()?.average(&key).filter(|x| x.len() == legal.len())?;
        let i = self.sample_bp(&strat);
        let desc = strat.iter().zip(&legal).map(|(p, a)| format!("{}{:.0}%", *a as char, p * 100.0)).collect::<Vec<_>>().join(" ");
        let mut r = self.blueprint_to_real(st, legal[i]);
        r.info = format!("{} 블루프린트 {b} [{desc}] → {}", ["", "플랍", "턴", "리버"][street], legal[i] as char);
        Some(r)
    }

    /// 프리플랍+플랍을 블루프린트 확률로 거른 레인지 (턴 시작용). 플랍이 블루프린트로 안 옮겨지면 None
    fn blueprint_ranges(&mut self, st: &Real, my_hole: [Card; 2], me: usize, board: &[Card]) -> Option<[Vec<(Card, Card, f32)>; 2]> {
        let (_, steps) = self.bp_path(st, 1)?;
        let mut r = self.preflop_ranges(st, my_hole, me, board);
        let flop_steps: Vec<_> = steps.into_iter().filter(|x| x.1 == 1).collect();
        let samples = self.blueprint.as_ref()?.equity_samples.max(400);
        for seat in 0..2 {
            let mine: Vec<_> = flop_steps.iter().filter(|x| x.0 == seat).collect();
            if mine.is_empty() {
                continue;
            }
            let combos: Vec<(Card, Card, f32)> = r[seat].clone();
            for (k, (a, b, w)) in combos.into_iter().enumerate() {
                if w <= 0.0 {
                    continue;
                }
                let bucket = self.bp_bucket([a, b], &board[..3], samples);
                let bp = self.blueprint.as_ref()?;
                let mut x = w;
                for (_, _, hist, idx, n) in &mine {
                    let key = format!("{bucket}|{hist}");
                    let s = bp.average(&key).filter(|s| s.len() == *n).unwrap_or_else(|| vec![1.0 / *n as f32; *n]);
                    x *= if seat != me { s[*idx].max(self.cfg.range_floor) } else { s[*idx] };
                }
                r[seat][k].2 = x;
            }
        }
        Some(r)
    }

    fn preflop(&mut self, st: &Real, hole: [Card; 2], me: usize) -> Reply {
        let class = holdem::preflop_class(hole);
        if let (Some(bp), Some((s, _))) = (self.blueprint.as_ref(), self.bp_path(st, 0)) {
            if !s.is_terminal() && s.street == 0 && s.to_act == me {
                let legal = s.legal_actions();
                let key = format!("{class}|{}", s.history);
                if let Some(strat) = bp.average(&key) {
                    if strat.len() == legal.len() {
                        let i = self.sample_bp(&strat);
                        let a = legal[i];
                        let desc = strat.iter().zip(&legal).map(|(p, a)| format!("{}{:.0}%", *a as char, p * 100.0)).collect::<Vec<_>>().join(" ");
                        let mut r = self.blueprint_to_real(st, a);
                        r.info = format!("프리플랍 {class} [{desc}] → {}", a as char);
                        return r;
                    }
                }
            }
        }
        // 블루프린트로 못 읽는 상황: 승률로 간단히
        let mut r = self.fallback(st, hole, &[]);
        r.info = format!("프리플랍 {class} 대체 판단: {}", r.info);
        r
    }

    fn blueprint_to_real(&self, st: &Real, a: u8) -> Reply {
        let to_call = st.to_call();
        let p = st.to_act;
        let mk = |k: &str, to: f64| Reply { kind: k.into(), to, info: String::new() };
        match a {
            FOLD => mk(if to_call > EPS { "fold" } else { "check" }, 0.0),
            CALL => mk(if to_call > EPS { "call" } else { "check" }, 0.0),
            ALLIN => mk("allin", st.street_bet[p] + st.remaining(p)),
            _ => {
                let frac = if a == HALF { 0.5 } else { 1.0 };
                let size = (frac * (st.pot() + to_call)).max(st.last_raise).max(st.bb);
                mk("raise", st.street_bet[1 - p] + size)
            }
        }
    }

    /// 블루프린트 프리플랍 전략으로 두 사람의 레인지 (자리 기준 [버튼, BB])
    fn preflop_ranges(&self, st: &Real, my_hole: [Card; 2], me: usize, board: &[Card]) -> [Vec<(Card, Card, f32)>; 2] {
        let bm = mask(board);
        let steps = self.bp_path(st, 0).map(|x| x.1);
        let mut out: [Vec<(Card, Card, f32)>; 2] = [Vec::new(), Vec::new()];
        for seat in 0..2 {
            let excl = if seat == me { bm } else { bm | mask(&my_hole) };
            let mut cache: HashMap<String, f32> = HashMap::new();
            for (a, b) in all_combos(excl) {
                let class = holdem::preflop_class([a, b]);
                let w = *cache.entry(class.clone()).or_insert_with(|| {
                    let (Some(bp), Some(steps)) = (self.blueprint.as_ref(), steps.as_ref()) else { return 1.0 };
                    let mut w = 1.0f32;
                    for (p, _, hist, idx, n) in steps {
                        if *p != seat {
                            continue;
                        }
                        let key = format!("{class}|{hist}");
                        let s = bp.average(&key).filter(|s| s.len() == *n).unwrap_or_else(|| vec![1.0 / *n as f32; *n]);
                        w *= if seat != me { s[*idx].max(self.cfg.range_floor) } else { s[*idx] };
                    }
                    w
                });
                out[seat].push((a, b, w));
            }
        }
        out
    }

    // ---------------------------------------------------------- 포스트플랍

    fn plan(&self, street: usize) -> &StreetPlan {
        match street {
            1 => &self.cfg.flop,
            2 => &self.cfg.turn,
            _ => &self.cfg.river,
        }
    }

    /// 레인지 정리: 비중 작은 핸드 빼기 (내 핸드는 남김), 솔버 좌석 순서로
    fn prune(&self, r: &[Vec<(Card, Card, f32)>; 2], keep: (usize, (Card, Card))) -> [Vec<(Card, Card, f32)>; 2] {
        let mut out: [Vec<(Card, Card, f32)>; 2] = [Vec::new(), Vec::new()];
        for seat in 0..2 {
            let mx = r[seat].iter().map(|x| x.2).fold(0f32, f32::max);
            let cut = mx * self.cfg.min_weight;
            out[solver_seat(seat)] = r[seat]
                .iter()
                .filter(|x| x.2 > cut || (seat == keep.0 && (x.0, x.1) == keep.1))
                .copied()
                .collect();
        }
        out
    }

    fn new_game(&self, street: usize, st_pot: f64, eff: f64, ranges: &[Vec<(Card, Card, f32)>; 2], board: &[Card], start: Option<StartState>) -> Result<Game, String> {
        let plan = self.plan(street);
        let sizes = match (&start, &plan.resolve) {
            (Some(_), Some(r)) => r.clone(),
            _ => plan.sizes.clone(),
        };
        let cfg = TreeConfig {
            pot: st_pot as f32,
            stack: eff as f32,
            sizes,
            max_raises: plan.max_raises,
            allin_threshold: 0.67,
            compress: true,
            start,
        };
        Game::new(board.to_vec(), ranges.clone(), cfg)
    }

    fn run_for(game: &mut Game, ms: u64, min_iters: u32) {
        let t0 = Instant::now();
        let mut done = 0;
        while done < min_iters || (t0.elapsed().as_millis() as u64) < ms {
            game.run_iteration();
            done += 1;
            if done > 5000 {
                break;
            }
        }
    }

    /// 스트리트 시작 레인지 (자리 기준). 캐시에 없으면 앞 스트리트부터 다시 만든다.
    fn street_ranges(&mut self, id: &str, st: &Real, hole: [Card; 2], board: &[Card], me: usize, street: usize) -> Result<[Vec<(Card, Card, f32)>; 2], String> {
        if let Some(r) = self.cache.get(id).and_then(|h| h.ranges.get(&street)) {
            return Ok(r.clone());
        }
        let bpr = if street == 2 && self.cfg.flop_blueprint { self.blueprint_ranges(st, hole, me, &board[..4]) } else { None };
        let r = if let Some(r) = bpr {
            r
        } else if street == 1 {
            self.preflop_ranges(st, hole, me, &board[..3])
        } else {
            // 앞 스트리트의 풀이가 있으면 그것으로, 없으면 짧게 다시 풀어서 레인지를 좁힌다
            let prev = self.street_ranges(id, st, hole, board, me, street - 1)?;
            let have = self.cache.get(id).and_then(|h| h.solve.as_ref()).map(|s| s.street == street - 1).unwrap_or(false);
            if !have {
                let nb = [0, 3, 4, 5][street - 1];
                let (pot, eff) = street_start(st, street - 1);
                let pr = self.prune(&prev, (me, ordered(hole[0], hole[1])));
                let mut g = self.new_game(street - 1, pot, eff, &pr, &board[..nb], None)?;
                Self::run_for(&mut g, (self.plan(street - 1).solve_ms as f64 * self.cfg.time_scale / 3.0) as u64, 2);
                self.cache_entry(id).solve = Some(StreetSolve { street: street - 1, game: g, prefix: 0 });
            }
            let solve = self.cache.get(id).unwrap().solve.as_ref().unwrap();
            let nb = [0, 3, 4, 5][street];
            update_ranges(&solve.game, &st.hist[street - 1][solve.prefix.min(st.hist[street - 1].len())..], &board[..nb], 1 - me, self.cfg.range_floor, 1.0)
        };
        let mut r = r;
        keep_mine(&mut r, me, hole);
        // 진단: 상대 레인지를 파일에 남긴다 (쇼다운에서 실제 패와 맞춰 보려고)
        if let Ok(path) = std::env::var("BOT_RANGE_LOG") {
            use std::io::Write;
            let opp: Vec<(String, f32)> = r[1 - me].iter().map(|(a, b, w)| (format!("{}{}", card_str(*a), card_str(*b)), *w)).collect();
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(f, "{}", serde_json::json!({"hand": id, "street": street, "opp": opp}));
            }
        }
        self.cache_entry(id).ranges.insert(street, r.clone());
        Ok(r)
    }

    fn cache_entry(&mut self, id: &str) -> &mut HandCache {
        let h = self.cache.entry(id.to_string()).or_insert_with(|| HandCache { solve: None, ranges: HashMap::new(), last_used: Instant::now() });
        h.last_used = Instant::now();
        h
    }

    fn postflop(&mut self, id: &str, st: &Real, hole: [Card; 2], board: &[Card], me: usize, budget: Option<u64>) -> Reply {
        let street = st.street;
        let res = (|| -> Result<Reply, String> {
            let ranges = self.street_ranges(id, st, hole, board, me, street)?;
            let fresh = !self.cache.get(id).and_then(|h| h.solve.as_ref()).map(|s| s.street == street).unwrap_or(false);
            let plan_ms = (self.plan(street).solve_ms as f64 * self.cfg.time_scale) as u64;
            let mut ms_left = budget.map(|b| b.min(plan_ms)).unwrap_or(plan_ms);
            if fresh {
                let (pot, eff) = street_start(st, street);
                let pr = self.prune(&ranges, (me, ordered(hole[0], hole[1])));
                let mut g = self.new_game(street, pot, eff, &pr, board, None)?;
                // 상대가 먼저 액션했으면 그 뒤에 다시 풀 수도 있으니 시간을 나눠 쓴다
                let ms = if st.hist[street].is_empty() { ms_left } else { ms_left / 2 };
                Self::run_for(&mut g, ms, 2);
                ms_left -= ms;
                self.cache_entry(id).solve = Some(StreetSolve { street, game: g, prefix: 0 });
            } else {
                ms_left = budget.map(|b| b.min(self.cfg.refine_ms)).unwrap_or(self.cfg.refine_ms);
            }
            // 트리에서 현재 위치 찾기. 실제 베팅 크기가 트리 크기와 많이 다르면 지금 자리에서 다시 푼다
            let need_resolve = {
                let s = self.cache.get(id).unwrap().solve.as_ref().unwrap();
                let acts = &st.hist[street][s.prefix.min(st.hist[street].len())..];
                let facing = st.to_call() > EPS && self.plan(street).resolve.is_some() && !acts.is_empty();
                match navigate(&s.game, acts) {
                    Some((_, _, dev)) => dev > self.cfg.resolve_dev || facing,
                    None => true,
                }
            };
            if need_resolve && !st.hist[street].is_empty() {
                let (pot, eff) = street_start(st, street);
                let now = {
                    let s = self.cache.get(id).unwrap().solve.as_ref().unwrap();
                    let acts = &st.hist[street][s.prefix.min(st.hist[street].len())..];
                    update_ranges(&s.game, acts, board, 1 - me, self.cfg.range_floor, if street == 3 { self.cfg.river_raise_sharpen } else { 1.0 })
                };
                let mut now = now;
                keep_mine(&mut now, me, hole);
                let pr = self.prune(&now, (me, ordered(hole[0], hole[1])));
                let raises = st.hist[street].iter().filter(|(_, a)| a.kind == "raise" || a.kind == "allin").count() as u32;
                let start = StartState {
                    bets: [(st.street_bet[1] / st.bb) as f32, (st.street_bet[0] / st.bb) as f32],
                    to_act: solver_seat(st.to_act),
                    acted: st.acted,
                    raises,
                };
                let mut g = self.new_game(street, pot, eff, &pr, board, Some(start))?;
                let want = if fresh { ms_left } else { (plan_ms / 2).max(self.cfg.refine_ms) };
                let ms = budget.map(|b| b.min(want)).unwrap_or(want);
                Self::run_for(&mut g, ms.max(200), 2);
                self.cache_entry(id).solve = Some(StreetSolve { street, game: g, prefix: st.hist[street].len() });
            } else if !fresh || ms_left > 0 {
                let s = self.cache_entry(id).solve.as_mut().unwrap();
                Self::run_for(&mut s.game, ms_left, 1);
            }
            let solve = self.cache.get(id).unwrap().solve.as_ref().unwrap();
            let g = &solve.game;
            let acts = &st.hist[street][solve.prefix.min(st.hist[street].len())..];
            let (node, tree, _) = navigate(g, acts).ok_or("트리에서 현재 위치를 못 찾음")?;
            let sp = solver_seat(me);
            if node.player != sp {
                return Err("트리 차례가 어긋남".into());
            }
            let (a, b) = ordered(hole[0], hole[1]);
            let hi = g.hands[sp].iter().position(|&h| h == (a, b)).ok_or("내 핸드가 레인지에 없음")?;
            let n_a = node.actions.len();
            let n_h = g.hands[sp].len();
            let avg = average_strategy(&node.strat_sum.get(), n_a, n_h);
            let strat: Vec<f32> = (0..n_a).map(|i| avg[i * n_h + hi]).collect();
            let i = sample_with(&mut self.rng, self.cfg.purify, &strat);
            let desc = node
                .actions
                .iter()
                .zip(&strat)
                .map(|(a, p)| format!("{}{:.0}%", short(a, node.pot), p * 100.0))
                .collect::<Vec<_>>()
                .join(" ");
            let mut r = tree_to_real(st, &tree, node.actions[i]);
            r.info = format!(
                "{} {} {}회 풀이, 레인지 {}/{} [{desc}] → {}",
                ["", "플랍", "턴", "리버"][street],
                board.iter().map(|&c| card_str(c)).collect::<String>(),
                g.iterations,
                g.hands[0].len(),
                g.hands[1].len(),
                short(&node.actions[i], node.pot)
            );
            Ok(r)
        })();
        match res {
            Ok(r) => r,
            Err(e) => {
                let mut r = self.fallback(st, hole, board);
                r.info = format!("대체 판단 ({e}): {}", r.info);
                r
            }
        }
    }

    /// 블루프린트 전략에서 뽑기: 덜 수렴한 작은 확률(예: A8o 5벳 올인 8%)은 버린다
    fn sample_bp(&mut self, strat: &[f32]) -> usize {
        sample_with(&mut self.rng, self.cfg.bp_purify, strat)
    }


    /// 아무것도 못 쓸 때: 무작위 핸드 대비 승률과 팟 오즈로
    fn fallback(&mut self, st: &Real, hole: [Card; 2], board: &[Card]) -> Reply {
        let eq = holdem::equity(hole, board, 300, &mut self.rng) as f64;
        let to_call = st.to_call();
        let odds = if to_call > EPS { to_call / (st.pot() + to_call) } else { 0.0 };
        let p = st.to_act;
        let mk = |k: &str, to: f64, info: String| Reply { kind: k.into(), to, info };
        if eq > 0.75 && st.can_raise() {
            let to = st.street_bet[1 - p] + (0.75 * (st.pot() + to_call)).max(st.bb);
            return mk("raise", to, format!("승률 {:.0}% → 레이즈", eq * 100.0));
        }
        if to_call <= EPS {
            return mk("check", 0.0, format!("승률 {:.0}% → 체크", eq * 100.0));
        }
        if eq > odds + 0.05 {
            mk("call", 0.0, format!("승률 {:.0}% > 필요 {:.0}% → 콜", eq * 100.0, odds * 100.0))
        } else {
            mk("fold", 0.0, format!("승률 {:.0}% < 필요 {:.0}% → 폴드", eq * 100.0, odds * 100.0))
        }
    }
}

/// 내 핸드는 내 레인지에 꼭 남긴다 (조금이라도 비중을 줘서)
fn keep_mine(r: &mut [Vec<(Card, Card, f32)>; 2], me: usize, hole: [Card; 2]) {
    let (a, b) = ordered(hole[0], hole[1]);
    let mx = r[me].iter().map(|x| x.2).fold(0f32, f32::max).max(1e-6);
    match r[me].iter_mut().find(|x| (x.0, x.1) == (a, b)) {
        Some(x) => x.2 = x.2.max(mx * 0.01),
        None => r[me].push((a, b, mx * 0.01)),
    }
}

fn sample_with(rng: &mut Rng, purify: f32, strat: &[f32]) -> usize {
    let keep: Vec<f32> = strat.iter().map(|&p| if p >= purify { p } else { 0.0 }).collect();
    let s: f32 = keep.iter().sum();
    let probs: Vec<f32> = if s > 0.0 { keep.iter().map(|p| p / s).collect() } else { strat.to_vec() };
    let mut x = rng.unit();
    for (i, &p) in probs.iter().enumerate() {
        if x < p {
            return i;
        }
        x -= p;
    }
    probs.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).map(|x| x.0).unwrap_or(0)
}

/// 스트리트 시작 시점의 팟과 유효 스택 (BB 단위)
fn street_start(st: &Real, street: usize) -> (f64, f64) {
    let c = st.starts[street];
    let pot = (c[0] + c[1]) / st.bb;
    let eff = (st.stack[0] - c[0]).min(st.stack[1] - c[1]) / st.bb;
    (pot, eff)
}

/// 트리 위치 상태 (BB 단위)
struct TreePos {
    street_bet: [f64; 2],
    pot_start: f64,
}

fn start_pos(g: &Game) -> TreePos {
    TreePos {
        street_bet: g.cfg.start.as_ref().map(|s| [s.bets[0] as f64, s.bets[1] as f64]).unwrap_or([0.0, 0.0]),
        pot_start: g.cfg.pot as f64,
    }
}

/// 실제 이번 스트리트 액션을 트리에서 따라가 현재 액션 노드를 찾는다.
/// 셋째 값은 베팅 크기를 트리 크기로 바꿀 때 가장 크게 어긋난 비율 (1.0 = 정확히 같음)
fn navigate<'a>(g: &'a Game, acts: &[(usize, Act)]) -> Option<(&'a crate::tree::ActionNode, TreePos, f64)> {
    let mut n = &g.root;
    let mut pos = start_pos(g);
    let mut dev = 1.0f64;
    for (seat, a) in acts {
        let Node::Action(an) = n else { return None };
        let sp = solver_seat(*seat);
        if an.player != sp {
            return None;
        }
        let i = match_action(an, &pos, sp, a)?;
        if let Action::Bet(t) | Action::Raise(t) = an.actions[i] {
            if a.kind == "raise" || a.kind == "bet" {
                let opp = pos.street_bet[1 - sp];
                let base = pos.pot_start + pos.street_bet[0] + pos.street_bet[1] + (opp - pos.street_bet[sp]);
                let (x, y) = ((a.to - opp) / base, (t as f64 - opp) / base);
                if x > 0.0 && y > 0.0 {
                    dev = dev.max((x / y).max(y / x));
                }
            }
        }
        match an.actions[i] {
            Action::Call => pos.street_bet[sp] = pos.street_bet[1 - sp],
            Action::Bet(t) | Action::Raise(t) | Action::AllIn(t) => pos.street_bet[sp] = t as f64,
            _ => {}
        }
        n = &an.children[i];
    }
    match n {
        Node::Action(an) => Some((an, pos, dev)),
        _ => None,
    }
}

/// 실제 액션 하나를 노드의 액션 인덱스로
fn match_action(an: &crate::tree::ActionNode, pos: &TreePos, sp: usize, a: &Act) -> Option<usize> {
    let find = |f: &dyn Fn(&Action) -> bool| an.actions.iter().position(|x| f(x));
    match a.kind.as_str() {
        "fold" => find(&|x| matches!(x, Action::Fold)),
        "check" => find(&|x| matches!(x, Action::Check)).or_else(|| find(&|x| matches!(x, Action::Call))),
        "call" => find(&|x| matches!(x, Action::Call)).or_else(|| find(&|x| matches!(x, Action::Check))),
        _ => {
            // a.to는 BB 단위로 바뀌어 들어온다 (to_bb_hist 참고)
            if a.kind == "allin" {
                if let Some(i) = find(&|x| matches!(x, Action::AllIn(_))) {
                    return Some(i);
                }
            }
            let opp = pos.street_bet[1 - sp];
            let pot_now = pos.pot_start + pos.street_bet[0] + pos.street_bet[1];
            let to_call = opp - pos.street_bet[sp];
            let base = pot_now + to_call;
            let idx: Vec<usize> = (0..an.actions.len())
                .filter(|&i| matches!(an.actions[i], Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)))
                .collect();
            let cands: Vec<f64> = idx
                .iter()
                .map(|&i| match an.actions[i] {
                    Action::Bet(t) | Action::Raise(t) | Action::AllIn(t) => (t as f64 - opp) / base,
                    _ => 0.0,
                })
                .collect();
            let x = (a.to - opp) / base;
            match map_size(&cands, x) {
                Some(k) => Some(idx[k]),
                // 트리에 레이즈가 없으면(최대 레이즈 수 도달) 콜로 본다
                None => find(&|x| matches!(x, Action::Call)),
            }
        }
    }
}

/// 트리 액션 → 실제 칩 액션 (현재 실제 팟에 같은 비율로)
fn tree_to_real(st: &Real, pos: &TreePos, a: Action) -> Reply {
    let p = st.to_act;
    let mk = |k: &str, to: f64| Reply { kind: k.into(), to, info: String::new() };
    match a {
        Action::Fold => mk("fold", 0.0),
        Action::Check => mk("check", 0.0),
        Action::Call => mk("call", 0.0),
        Action::AllIn(_) => mk("allin", st.street_bet[p] + st.remaining(p)),
        Action::Bet(t) | Action::Raise(t) => {
            let sp = solver_seat(p);
            let opp_t = pos.street_bet[1 - sp];
            let pot_t = pos.pot_start + pos.street_bet[0] + pos.street_bet[1];
            let base_t = pot_t + (opp_t - pos.street_bet[sp]);
            let frac = (t as f64 - opp_t) / base_t;
            let real_base = st.pot() + st.to_call();
            mk("raise", st.street_bet[1 - p] + frac * real_base)
        }
    }
}

fn short(a: &Action, pot: f32) -> String {
    match *a {
        Action::Fold => "폴드".into(),
        Action::Check => "체크".into(),
        Action::Call => "콜".into(),
        Action::Bet(x) => format!("베팅{:.0}%", x / pot * 100.0),
        Action::Raise(x) => format!("레이즈{x:.1}"),
        Action::AllIn(_) => "올인".into(),
    }
}

/// 끝난 스트리트의 실제 액션으로 레인지 갱신 (자리 기준 [버튼, BB]), 다음 보드 카드와 겹치는 핸드 제거
/// 액션을 따라 레인지를 좁힌다. 상대(opp 자리) 액션 확률은 floor 아래로 내리지 않는다:
/// GTO에서 벗어난 상대가 균형 전략에선 거의 안 하는 액션을 했을 때 레인지가 몇 콤보로 쪼그라드는 걸 막는다.
/// sharpen > 1이면 상대의 레이즈(베팅을 받고 올리는 것) 확률을 sharpen 제곱해서 레인지를 밸류 쪽으로 기울인다.
/// 봇들은 리버 레이즈에 블러프를 균형보다 적게 섞는 경향이 있다 (Slumbot 기록: 리버 레이즈에 콜한 16판 -421BB).
fn update_ranges(g: &Game, acts: &[(usize, Act)], next_board: &[Card], opp: usize, floor: f32, sharpen: f32) -> [Vec<(Card, Card, f32)>; 2] {
    let mut w: [Vec<f32>; 2] = [g.init_reach[0].clone(), g.init_reach[1].clone()];
    let mut n = &g.root;
    let mut pos = start_pos(g);
    for (seat, a) in acts {
        let Node::Action(an) = n else { break };
        let sp = solver_seat(*seat);
        if an.player != sp {
            break;
        }
        let Some(i) = match_action(an, &pos, sp, a) else { break };
        let n_a = an.actions.len();
        let n_h = g.hands[sp].len();
        let avg = average_strategy(&an.strat_sum.get(), n_a, n_h);
        let fl = if *seat == opp { floor } else { 0.0 };
        let is_raise = matches!(an.actions[i], Action::Raise(_) | Action::AllIn(_)) && pos.street_bet[1 - sp] > pos.street_bet[sp] + 1e-6;
        let k = if *seat == opp && is_raise { sharpen } else { 1.0 };
        for h in 0..n_h {
            let p = avg[i * n_h + h];
            w[sp][h] *= if k != 1.0 { p.powf(k).max(fl) } else { p.max(fl) };
        }
        match an.actions[i] {
            Action::Call => pos.street_bet[sp] = pos.street_bet[1 - sp],
            Action::Bet(t) | Action::Raise(t) | Action::AllIn(t) => pos.street_bet[sp] = t as f64,
            _ => {}
        }
        n = &an.children[i];
    }
    let bm = mask(next_board);
    let mut out: [Vec<(Card, Card, f32)>; 2] = [Vec::new(), Vec::new()];
    for sp in 0..2 {
        let seat = solver_seat(sp);
        out[seat] = g.hands[sp]
            .iter()
            .zip(&w[sp])
            .filter(|(h, x)| **x > 0.0 && bm & ((1u64 << h.0) | (1u64 << h.1)) == 0)
            .map(|(h, x)| (h.0, h.1, *x))
            .collect();
    }
    out
}

/// 요청의 액션 금액(칩)을 BB 단위로 바꾼 상태. 엔진 안에서는 이걸 쓴다.
pub fn to_bb(req: &Request) -> Request {
    let k = 1.0 / req.bb;
    let mut r = req.clone();
    r.sb *= k;
    r.bb = 1.0;
    r.stacks = [req.stacks[0] * k, req.stacks[1] * k];
    for a in r.actions.iter_mut() {
        a.to *= k;
    }
    r
}

/// 칩 단위 요청을 받아 칩 단위 답을 돌려준다
pub fn decide_chips(engine: &mut Engine, req: &Request) -> Result<Reply, String> {
    let r = to_bb(req);
    let mut out = engine.decide(&r)?;
    out.to *= req.bb;
    out.to = (out.to * 100.0).round() / 100.0;
    Ok(out)
}
