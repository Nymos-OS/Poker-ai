// Python 규칙과 일치하는지 확인용: 입력 줄 "덱(쉼표) 액션문자열" → 각 단계 합법 액션, 최종 히스토리, 손익
use gto_solver::holdem::State;
use std::io::BufRead;
fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (d, acts) = line.split_once(' ').unwrap();
        let deck: Vec<u8> = d.split(',').map(|x| x.parse().unwrap()).collect();
        let mut s = State::new_hand(&deck, 200);
        let mut legal = Vec::new();
        for a in acts.bytes() {
            legal.push(String::from_utf8(s.legal_actions()).unwrap());
            s = s.apply(a);
        }
        println!("{} {} {}", legal.join(","), s.history, s.payoff(0));
    }
}
