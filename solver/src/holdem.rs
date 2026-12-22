//! 1:1 노리밋 홀덤 전체 게임 + 외부 샘플링 MCCFR 학습기.
//!
//! Python `poker_ai/game.py`, `abstraction.py`, `cfr.py`와 규칙, 정보 집합 키, 저장 형식이 같다.
//! 그래서 여기서 학습한 모델을 Python `play.py`, `evaluate.py`가 그대로 쓴다.

use crate::cards::{rank, suit, Card, RANKS};
use crate::eval::evaluate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

pub const SMALL_BLIND: i32 = 1;
pub const BIG_BLIND: i32 = 2;
pub const DEFAULT_STACK: i32 = 200;
const MAX_RAISES: [u32; 4] = [3, 2, 2, 2];
pub const POSTFLOP_BUCKETS: usize = 10;

pub const FOLD: u8 = b'f';
pub const CALL: u8 = b'c';
pub const HALF: u8 = b'h';
pub const POT: u8 = b'p';
pub const ALLIN: u8 = b'a';

// ------------------------------------------------------------------ 난수

#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
    #[inline]
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}

// ------------------------------------------------------------------ 게임

#[derive(Clone)]
pub struct State {
    pub hole: [[Card; 2]; 2],
    pub board: [Card; 5],
    pub stack: i32,
    pub street: usize,
    pub committed: [i32; 2],
    pub street_bet: [i32; 2],
    pub to_act: usize,
    pub acted: u32,
    pub raises: u32,
    pub last_raise: i32,
    pub folded: i32,
    pub history: String, // 스트리트 구분은 '/'
}

impl State {
    pub fn new_hand(deck: &[Card], stack: i32) -> Self {
        Self {
            hole: [[deck[0], deck[1]], [deck[2], deck[3]]],
            board: [deck[4], deck[5], deck[6], deck[7], deck[8]],
            stack,
            street: 0,
            committed: [SMALL_BLIND, BIG_BLIND],
            street_bet: [SMALL_BLIND, BIG_BLIND],
            to_act: 0,
            acted: 0,
            raises: 0,
            last_raise: BIG_BLIND,
            folded: -1,
            history: String::new(),
        }
    }

    #[inline]
    pub fn pot(&self) -> i32 {
        self.committed[0] + self.committed[1]
    }
    #[inline]
    pub fn remaining(&self, p: usize) -> i32 {
        self.stack - self.committed[p]
    }
    #[inline]
    pub fn to_call(&self) -> i32 {
        let p = self.to_act;
        self.street_bet[1 - p] - self.street_bet[p]
    }
    #[inline]
    pub fn is_terminal(&self) -> bool {
        self.folded >= 0 || self.street >= 4
    }
    pub fn visible_board(&self) -> &[Card] {
        &self.board[..[0, 3, 4, 5][self.street.min(3)]]
    }

    pub fn raise_to(&self, action: u8) -> i32 {
        let p = self.to_act;
        let opp_bet = self.street_bet[1 - p];
        let max_to = self.street_bet[p] + self.remaining(p);
        if action == ALLIN {
            return max_to;
        }
        let frac = if action == HALF { 0.5 } else { 1.0 };
        // Python round()와 같은 은행가 반올림
        let size = (frac * (self.pot() + self.to_call()) as f64).round_ties_even() as i32;
        let size = size.max(self.last_raise).max(BIG_BLIND);
        (opp_bet + size).min(max_to)
    }

    pub fn legal_actions(&self) -> Vec<u8> {
        if self.is_terminal() {
            return vec![];
        }
        let p = self.to_act;
        let mut acts = Vec::with_capacity(5);
        if self.to_call() > 0 {
            acts.push(FOLD);
        }
        acts.push(CALL);
        if self.remaining(1 - p) == 0 || self.remaining(p) <= self.to_call() {
            return acts;
        }
        let max_to = self.street_bet[p] + self.remaining(p);
        if self.raises < MAX_RAISES[self.street] {
            let mut seen = -1;
            for a in [HALF, POT] {
                let t = self.raise_to(a);
                if t < max_to && t != seen {
                    seen = t;
                    acts.push(a);
                }
            }
        }
        // 프리플랍 올인은 팟 레이즈가 스택의 1/3 이상일 때나 더 레이즈할 수 없을 때만.
        // (200BB에서 JJ·AKo를 민레이즈에 70%씩 올인하던 문제: 추상화된 포스트플랍이 약해서 올인이 과하게 좋아 보임)
        if self.street == 0 && self.raises < MAX_RAISES[0] && self.raise_to(POT) * 3 < max_to {
            return acts;
        }
        acts.push(ALLIN);
        acts
    }

    pub fn apply(&self, action: u8) -> State {
        let p = self.to_act;
        let mut s = self.clone();
        s.history.push(action as char);
        if action == FOLD {
            s.folded = p as i32;
            return s;
        }
        let amt;
        if action == CALL {
            amt = self.to_call().min(self.remaining(p));
        } else {
            let target = self.raise_to(action);
            amt = target - self.street_bet[p];
            let inc = target - self.street_bet[1 - p];
            if inc > 0 {
                s.last_raise = s.last_raise.max(inc);
                s.raises += 1;
            }
        }
        s.committed[p] += amt;
        s.street_bet[p] += amt;
        s.to_act = 1 - p;
        s.acted += 1;
        let equal = s.street_bet[0] == s.street_bet[1];
        let allin = s.remaining(0) == 0 || s.remaining(1) == 0;
        if action == CALL && ((s.acted >= 2 && equal) || allin) {
            if allin || s.street == 3 {
                s.street = 4;
            } else {
                s.street += 1;
                s.street_bet = [0, 0];
                s.to_act = 1;
                s.acted = 0;
                s.raises = 0;
                s.last_raise = BIG_BLIND;
                s.history.push('/');
            }
        }
        s
    }

    pub fn payoff(&self, p: usize) -> f32 {
        if self.folded >= 0 {
            return if self.folded as usize == p { -self.committed[p] } else { self.committed[1 - p] } as f32;
        }
        let mk = |h: [Card; 2]| {
            let mut c = [0u8; 7];
            c[..2].copy_from_slice(&h);
            c[2..].copy_from_slice(&self.board);
            evaluate(&c)
        };
        let (s0, s1) = (mk(self.hole[0]), mk(self.hole[1]));
        if s0 == s1 {
            return 0.0;
        }
        let winner = if s0 > s1 { 0 } else { 1 };
        if winner == p { self.committed[1 - p] as f32 } else { -self.committed[p] as f32 }
    }
}

// ------------------------------------------------------------------ 추상화

pub fn preflop_class(hole: [Card; 2]) -> String {
    let (r1, r2) = {
        let (a, b) = (rank(hole[0]), rank(hole[1]));
        if a >= b { (a, b) } else { (b, a) }
    };
    let c = |r: u8| RANKS[r as usize] as char;
    if r1 == r2 {
        format!("{}{}", c(r1), c(r1))
    } else {
        format!("{}{}{}", c(r1), c(r2), if suit(hole[0]) == suit(hole[1]) { 's' } else { 'o' })
    }
}

pub fn equity(hole: [Card; 2], board: &[Card], samples: usize, rng: &mut Rng) -> f32 {
    let mut used = 0u64;
    for &c in hole.iter().chain(board) {
        used |= 1 << c;
    }
    let rest: Vec<Card> = (0..52u8).filter(|c| used & (1 << c) == 0).collect();
    let need = 2 + (5 - board.len());
    let mut deck = rest.clone();
    let mut total = 0f32;
    let mut a = [0u8; 7];
    let mut b = [0u8; 7];
    for _ in 0..samples {
        // 부분 셔플로 need장 뽑기
        for i in 0..need {
            let j = i + rng.below(deck.len() - i);
            deck.swap(i, j);
        }
        let mut k = 0;
        for &c in board {
            a[k] = c;
            b[k] = c;
            k += 1;
        }
        for &c in &deck[2..need] {
            a[k] = c;
            b[k] = c;
            k += 1;
        }
        a[5] = hole[0];
        a[6] = hole[1];
        b[5] = deck[0];
        b[6] = deck[1];
        let (x, y) = (evaluate(&a), evaluate(&b));
        total += if x > y { 1.0 } else if x == y { 0.5 } else { 0.0 };
    }
    total / samples as f32
}

/// 승률(남은 카드까지 다 깔았을 때)과 현재 강도(지금 보드 기준으로 상대 핸드를 이기는 비율)를 같이 추정
pub fn equity_and_strength(hole: [Card; 2], board: &[Card], samples: usize, rng: &mut Rng) -> (f32, f32) {
    let mut used = 0u64;
    for &c in hole.iter().chain(board) {
        used |= 1 << c;
    }
    let mut deck: Vec<Card> = (0..52u8).filter(|c| used & (1 << c) == 0).collect();
    let need = 2 + (5 - board.len());
    let n = board.len();
    let (mut eq, mut hs) = (0f32, 0f32);
    let mut a = [0u8; 7];
    let mut b = [0u8; 7];
    for _ in 0..samples {
        for i in 0..need {
            let j = i + rng.below(deck.len() - i);
            deck.swap(i, j);
        }
        a[..n].copy_from_slice(board);
        b[..n].copy_from_slice(board);
        a[n] = hole[0];
        a[n + 1] = hole[1];
        b[n] = deck[0];
        b[n + 1] = deck[1];
        let (x, y) = (evaluate(&a[..n + 2]), evaluate(&b[..n + 2]));
        hs += if x > y { 1.0 } else if x == y { 0.5 } else { 0.0 };
        let mut k = n + 2;
        for &c in &deck[2..need] {
            a[k] = c;
            b[k] = c;
            k += 1;
        }
        let (x, y) = (evaluate(&a), evaluate(&b));
        eq += if x > y { 1.0 } else if x == y { 0.5 } else { 0.0 };
    }
    (eq / samples as f32, hs / samples as f32)
}

pub const V2_EQUITY_BUCKETS: usize = 20;

/// 추상화 버전별 버킷 이름.
/// - v1: 승률 10구간
/// - v2: 승률 20구간 + (플랍/턴) 드로우 성격 4단계
///   n = 지금은 강하지만 따라잡히기 쉬움, 0 = 변화 적음, 1 = 약한 드로우, 2 = 강한 드로우
pub fn bucket_v(version: u32, hole: [Card; 2], board: &[Card], samples: usize, rng: &mut Rng) -> String {
    if board.is_empty() {
        return preflop_class(hole);
    }
    if version <= 1 {
        let eq = equity(hole, board, samples, rng);
        return ((eq * POSTFLOP_BUCKETS as f32) as usize).min(POSTFLOP_BUCKETS - 1).to_string();
    }
    let (eq, hs) = equity_and_strength(hole, board, samples, rng);
    let e = ((eq * V2_EQUITY_BUCKETS as f32) as usize).min(V2_EQUITY_BUCKETS - 1);
    if board.len() == 5 {
        return e.to_string();
    }
    let d = eq - hs;
    let tag = if d < -0.05 { 'n' } else if d < 0.05 { '0' } else if d < 0.15 { '1' } else { '2' };
    format!("{e}{tag}")
}

pub fn bucket(hole: [Card; 2], board: &[Card], samples: usize, rng: &mut Rng) -> String {
    bucket_v(1, hole, board, samples, rng)
}

// ------------------------------------------------------------------ 학습

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Entry {
    pub regret: Vec<f32>,
    pub strategy_sum: Vec<f32>,
}

const SHARDS: usize = 256;

pub struct Trainer {
    shards: Vec<Mutex<HashMap<String, Entry>>>,
    pub iterations: AtomicU64,
    pub stack: i32,
    pub equity_samples: usize,
    /// 상황 구분(추상화) 버전: 1 = 승률 10구간, 2 = 승률 20구간 × 드로우 4단계
    pub abstraction: u32,
}

fn shard_of(key: &str) -> usize {
    // FNV-1a
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h as usize) % SHARDS
}

#[derive(Serialize, Deserialize)]
struct SaveFile {
    format: String,
    iterations: u64,
    stack: i32,
    equity_samples: usize,
    #[serde(default = "v1")]
    abstraction: u32,
    regret: HashMap<String, Vec<f32>>,
    strategy_sum: HashMap<String, Vec<f32>>,
}

fn v1() -> u32 {
    1
}

struct Walker<'a> {
    t: &'a Trainer,
    rng: Rng,
    cache: [[Option<String>; 4]; 2],
    iteration: f32,
}

impl Trainer {
    pub fn new(stack: i32, equity_samples: usize, abstraction: u32) -> Self {
        Self {
            shards: (0..SHARDS).map(|_| Mutex::new(HashMap::new())).collect(),
            iterations: AtomicU64::new(0),
            stack,
            equity_samples,
            abstraction,
        }
    }

    /// 정보 집합의 평균 전략 (학습 중 한 번도 안 나온 상황이면 None)
    pub fn average(&self, key: &str) -> Option<Vec<f32>> {
        let sh = self.shards[shard_of(key)].lock().unwrap();
        sh.get(key).map(|e| {
            let s: f32 = e.strategy_sum.iter().sum();
            let n = e.strategy_sum.len();
            if s > 0.0 { e.strategy_sum.iter().map(|x| x / s).collect() } else { vec![1.0 / n as f32; n] }
        })
    }

    pub fn len(&self) -> usize {
        self.shards.iter().map(|s| s.lock().unwrap().len()).sum()
    }

    /// 한 스레드에서 n번 반복
    pub fn train(&self, n: u64, seed: u64) {
        let mut w = Walker { t: self, rng: Rng::new(seed), cache: Default::default(), iteration: 0.0 };
        let mut deck: Vec<Card> = (0..52).collect();
        for _ in 0..n {
            let it = self.iterations.fetch_add(1, Ordering::Relaxed) + 1;
            w.iteration = it as f32;
            for p in 0..2 {
                w.rng.shuffle(&mut deck);
                w.cache = Default::default();
                let s = State::new_hand(&deck, self.stack);
                w.traverse(&s, p);
            }
        }
    }

    pub fn save(&self, path: &str) -> std::io::Result<()> {
        let mut regret = HashMap::new();
        let mut strategy_sum = HashMap::new();
        for sh in &self.shards {
            for (k, e) in sh.lock().unwrap().iter() {
                regret.insert(k.clone(), e.regret.clone());
                if e.strategy_sum.iter().any(|&x| x > 0.0) {
                    strategy_sum.insert(k.clone(), e.strategy_sum.clone());
                }
            }
        }
        let data = SaveFile {
            format: "poker-ai-mccfr-v1".into(),
            iterations: self.iterations.load(Ordering::Relaxed),
            stack: self.stack,
            equity_samples: self.equity_samples,
            abstraction: self.abstraction,
            regret,
            strategy_sum,
        };
        if let Some(dir) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = format!("{path}.tmp");
        {
            let f = std::fs::File::create(&tmp)?;
            let mut gz = flate2::write::GzEncoder::new(std::io::BufWriter::new(f), flate2::Compression::fast());
            serde_json::to_writer(&mut gz, &data)?;
            gz.finish()?.flush()?;
        }
        std::fs::rename(tmp, path)
    }

    pub fn load(path: &str) -> std::io::Result<Self> {
        let f = std::fs::File::open(path)?;
        let mut s = String::new();
        flate2::read::GzDecoder::new(std::io::BufReader::new(f)).read_to_string(&mut s)?;
        let data: SaveFile = serde_json::from_str(&s)?;
        let t = Trainer::new(data.stack, data.equity_samples, data.abstraction);
        t.iterations.store(data.iterations, Ordering::Relaxed);
        let mut ss = data.strategy_sum;
        for (k, r) in data.regret {
            let n = r.len();
            let e = Entry { regret: r, strategy_sum: ss.remove(&k).unwrap_or_else(|| vec![0.0; n]) };
            t.shards[shard_of(&k)].lock().unwrap().insert(k, e);
        }
        Ok(t)
    }
}

impl Walker<'_> {
    fn key(&mut self, s: &State) -> String {
        let (p, st) = (s.to_act, s.street);
        if self.cache[p][st].is_none() {
            let b = bucket_v(self.t.abstraction, s.hole[p], s.visible_board(), self.t.equity_samples, &mut self.rng);
            self.cache[p][st] = Some(b);
        }
        let mut k = self.cache[p][st].clone().unwrap();
        k.push('|');
        k.push_str(&s.history);
        k
    }

    fn strategy(&self, key: &str, n: usize) -> Vec<f32> {
        let sh = self.t.shards[shard_of(key)].lock().unwrap();
        match sh.get(key) {
            Some(e) => {
                let pos: Vec<f32> = e.regret.iter().map(|&x| x.max(0.0)).collect();
                let s: f32 = pos.iter().sum();
                if s > 0.0 { pos.iter().map(|x| x / s).collect() } else { vec![1.0 / n as f32; n] }
            }
            None => vec![1.0 / n as f32; n],
        }
    }

    fn traverse(&mut self, s: &State, p: usize) -> f32 {
        if s.is_terminal() {
            return s.payoff(p);
        }
        let actions = s.legal_actions();
        let n = actions.len();
        let key = self.key(s);
        let strat = self.strategy(&key, n);

        if s.to_act == p {
            let utils: Vec<f32> = actions.iter().map(|&a| self.traverse(&s.apply(a), p)).collect();
            let node: f32 = strat.iter().zip(&utils).map(|(a, b)| a * b).sum();
            let mut sh = self.t.shards[shard_of(&key)].lock().unwrap();
            let e = sh.entry(key).or_insert_with(|| Entry { regret: vec![0.0; n], strategy_sum: vec![0.0; n] });
            for i in 0..n {
                // Regret Matching+
                e.regret[i] = (e.regret[i] + utils[i] - node).max(0.0);
            }
            return node;
        }

        {
            let mut sh = self.t.shards[shard_of(&key)].lock().unwrap();
            let e = sh.entry(key).or_insert_with(|| Entry { regret: vec![0.0; n], strategy_sum: vec![0.0; n] });
            for i in 0..n {
                e.strategy_sum[i] += self.iteration * strat[i];
            }
        }
        let mut x = self.rng.unit();
        let mut pick = n - 1;
        for (i, &w) in strat.iter().enumerate() {
            if x < w {
                pick = i;
                break;
            }
            x -= w;
        }
        self.traverse(&s.apply(actions[pick]), p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limp_check_to_flop() {
        let deck: Vec<Card> = (0..52).collect();
        let s = State::new_hand(&deck, 200).apply(CALL);
        assert_eq!((s.street, s.to_act), (0, 1));
        let s = s.apply(CALL);
        assert_eq!((s.street, s.to_act, s.pot()), (1, 1, 4));
        assert_eq!(s.history, "cc/");
    }

    #[test]
    fn pot_raise_and_allin() {
        let deck: Vec<Card> = (0..52).collect();
        let s = State::new_hand(&deck, 200);
        assert_eq!(s.raise_to(POT), 6);
        let s = s.apply(ALLIN).apply(CALL);
        assert!(s.is_terminal());
        assert_eq!(s.pot(), 400);
    }

    #[test]
    fn zero_sum_random() {
        let mut rng = Rng::new(1);
        let mut deck: Vec<Card> = (0..52).collect();
        for _ in 0..2000 {
            rng.shuffle(&mut deck);
            let mut s = State::new_hand(&deck, 200);
            while !s.is_terminal() {
                let a = s.legal_actions();
                s = s.apply(a[rng.below(a.len())]);
            }
            assert_eq!(s.payoff(0) + s.payoff(1), 0.0);
        }
    }

    #[test]
    fn equity_strength_matches_python() {
        // Python poker_ai.abstraction.equity_and_strength 20000샘플: AhKh (0.726, 0.597), QsQd (0.959, 1.0)
        let c = crate::cards::parse_cards("AhKhQsQdQh7h2c").unwrap();
        let board = &c[4..];
        let mut rng = Rng::new(7);
        let (e, h) = equity_and_strength([c[0], c[1]], board, 20000, &mut rng);
        assert!((e - 0.726).abs() < 0.015 && (h - 0.597).abs() < 0.015, "{e} {h}");
        let (e, h) = equity_and_strength([c[2], c[3]], board, 20000, &mut rng);
        assert!((e - 0.959).abs() < 0.01 && (h - 1.0).abs() < 0.001, "{e} {h}");
        assert_eq!(bucket_v(2, [c[2], c[3]], &c[4..], 20000, &mut rng), "190");
    }

    #[test]
    fn classes() {
        let c = |s: &str| {
            let v = crate::cards::parse_cards(s).unwrap();
            preflop_class([v[0], v[1]])
        };
        assert_eq!(c("AhKh"), "AKs");
        assert_eq!(c("2c7d"), "72o");
        assert_eq!(c("QsQd"), "QQ");
    }
}
