# Poker AI

1:1 노리밋 텍사스 홀덤 AI. 직접 학습시키고, 학습된 AI와 터미널에서 대결할 수 있다.
외부 라이브러리 없이 Python 3.10+ 만 있으면 된다.

## 빠른 시작 (Windows / VS Code 터미널)

```powershell
python train.py --iterations 20000     # 학습 (약 2~3분), models/bot.pkl.gz 에 저장
python evaluate.py                     # 기준 봇들과 대결해서 실력 확인
python play.py                         # AI와 대결 (--show-ai 를 붙이면 AI의 액션 확률이 보임)
```

- 같은 명령을 다시 실행하면 **이어서 학습**한다. 처음부터 하려면 `--fresh`.
- 학습 중 `Ctrl+C`로 멈춰도 그때까지 학습한 내용은 저장된다.
- `--eval-every 10000` 을 붙이면 학습 중간중간 실력 변화를 보여준다.
- 여러 모델을 따로 키우려면 `--model models/이름.pkl.gz`.

충분히 강해지려면 수십만~수백만 회가 필요하다. 밤새 돌려두는 걸 추천:
`python train.py -n 2000000 --eval-every 100000`

## 빠른 학습 (Rust, 추천)

Python 학습기보다 약 100배 빠르다 (4코어 기준 초당 1만 6천 회, Python은 140회).
규칙, 상황 구분, 모델 형식이 Python과 같아서 학습한 모델을 `play.py`, `evaluate.py`가 그대로 쓴다.

```powershell
cd solver
cargo build --release
cd ..
.\solver\target\release\holdem-train.exe -n 5000000      # 500만 회 (약 5분), models\bot.json.gz 에 저장
python evaluate.py                                          # bot.json.gz 가 있으면 자동으로 그걸 씀
python play.py --show-ai
```

- 다시 실행하면 이어서 학습, `--fresh`는 처음부터, `--threads N`으로 코어 수 지정
- 50만 회마다 자동 저장 (`--save-every`로 조절). Ctrl+C로 끄면 마지막 저장 시점부터 이어진다
- Rust 설치: https://rustup.rs

| 모델 | vs 랜덤 봇 | vs 콜만 하는 봇 |
|---|---|---|
| Python 3천 회 | +198 BB/100 | +324 BB/100 |
| Rust 200만 회 (2분) | +349 BB/100 | +573 BB/100 |

두 모델끼리 6천 핸드 붙이면 Rust 200만 회 모델이 +293 BB/100으로 이긴다.

## 어떻게 학습하나

**MCCFR (Monte Carlo Counterfactual Regret Minimization)** 를 쓴다. 포커 AI(Libratus, Pluribus)의 핵심 알고리즘이다.

1. AI가 자기 자신과 한 판을 둔다.
2. 각 상황에서 "다른 액션을 했으면 얼마나 더 벌었을까"(후회값)를 기록한다.
3. 후회값이 큰 액션을 더 자주 고르도록 전략을 고친다.
4. 이걸 반복하면 평균 전략이 내쉬 균형(GTO, 상대가 뭘 해도 장기적으로 지지 않는 전략)에 가까워진다.

경우의 수를 줄이려고 **추상화**를 쓴다.

| 항목 | 방식 |
|---|---|
| 프리플랍 카드 | 169가지 핸드 종류 (AKs, 72o, QQ …) |
| 플랍 이후 카드 | 랜덤 상대 대비 승률을 10구간으로 묶음 |
| 베팅 크기 | 폴드 / 체크·콜 / 하프팟 / 팟 / 올인 |
| 레이즈 횟수 | 프리플랍 3번, 이후 스트리트 2번까지 (그다음엔 올인만) |

## 파일 구조

```
poker_ai/
  cards.py        카드, 7장 핸드 평가기
  game.py         홀덤 규칙 (블라인드 1/2, 스택 200칩 = 100BB)
  abstraction.py  카드 추상화 (버킷)
  cfr.py          MCCFR 학습기, 저장/불러오기, Bot
  baselines.py    비교용 단순 봇 (랜덤, 콜만, 폴드만)
  evaluate.py     대결로 실력 측정
train.py / evaluate.py / play.py
tests/            pytest
```

## 정밀 솔버 (`solver/`, Rust)

학습 서비스의 정답표를 만드는 솔버. 플랍(또는 턴, 리버) 하나와 양쪽 레인지를 주면
그 이후를 **턴/리버 카드 전부 열거해서** Discounted CFR로 정밀하게 푼다.
착취도(정답과의 거리, 팟 대비 %)를 계산해서 목표 정확도에 도달하면 멈춘다.

```powershell
cd solver
cargo build --release
.\target\release\gto-solver examples\btn_vs_bb_srp.json result.json             # 풀기
.\target\release\gto-solver examples\btn_vs_bb_srp.json --estimate              # 메모리만 미리 확인
cargo test --release                                                              # 검증 테스트
```

설정 파일 예시는 `solver/examples/btn_vs_bb_srp.json`. 레인지는 `AA,KQs,A5s-A2s,22-99,AhKh,AQo:0.5` 형식.
결과 JSON에는 착취도, 핸드별 기대값, 첫 스트리트 액션 노드별 핸드 전략이 들어간다.

**검증**: 리버 양극화 레인지 대 블러프캐처 문제(이론상 블러프 37.5%, 콜 50%)에서
블러프 37.4%, 콜 50.0%로 이론값과 일치.

**측정** (4코어, BTN vs BB 싱글레이즈드 팟, 플랍 K♠7♦2♣, 베팅 1사이즈씩):
메모리 3.6GB, 200회 6분, 착취도 1.4% 팟. 결과는 알려진 이론과 같이 BB 체크 99%, BTN 33% 씨벳 99%.

## 다음 단계 아이디어

- 학습 속도 개선 (멀티프로세싱, numpy/numba)
- 더 정교한 추상화 (승률 분포 기반 버킷, 베팅 크기 추가)
- 웹 화면에서 대결
- 내가 둔 핸드를 AI 전략과 비교해 코칭
