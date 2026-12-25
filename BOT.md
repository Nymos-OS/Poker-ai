# 대회용 헤즈업 봇

헤즈업(1:1) 노리밋 홀덤 봇 대회에 나가기 위한 봇. 엔진은 하나이고, 사이트마다 얇은 연결부(어댑터)만 붙인다.
현금이 걸린 포커 사이트에서 쓰는 건 그 사이트 규칙 위반이라 어댑터를 만들지 않는다. 봇끼리 겨루는 대회 전용이다.

## 구조

| 단계 | 방식 |
|---|---|
| 프리플랍, 플랍 | 미리 학습한 전체 게임 AI(블루프린트, MCCFR)를 따른다. 상대 베팅 크기는 가장 가까운 학습 크기로 바꿔 읽는다 |
| 턴, 리버 | 지금까지의 액션으로 좁힌 두 사람의 레인지로 그 자리에서 솔버를 돌린다 |
| 상대가 트리에 없는 크기로 베팅하거나 베팅을 마주했을 때 | 그 시점부터 다시 푼다 (레이즈 크기는 이때만 넣어 처음 풀이를 가볍게) |

자체 대결(같은 카드로 자리 바꿔 3000판)에서 턴·리버 실시간 풀이를 쓰는 쪽이 블루프린트만 쓰는 쪽을
100판당 +52BB (95% 오차 ±42) 이겼다.

## 빌드와 학습

```bash
cd solver && cargo build --release
# 200BB(대회 표준, 블라인드 50/100 스택 20000)용 블루프린트. 4코어에서 약 15시간
solver/target/release/holdem-train -n 300000000 -m models/bp_v2_200bb.json.gz --abstraction 2 --stack 400 --save-every 5000000
# 100BB용
solver/target/release/holdem-train -n 300000000 -m models/bp_v2_100bb.json.gz --abstraction 2 --stack 200 --save-every 5000000
```

멈췄다가 같은 명령을 다시 실행하면 이어서 학습한다. 블루프린트는 쉼표로 여러 개를 주면 핸드마다 유효 스택에 가장 가까운 것을 쓴다.

## 엔진 직접 쓰기

`solver/target/release/poker-bot --blueprint models/bp_v2_200bb_final.json.gz,models/bp_v2_100bb_final.json.gz [--config 설정.json]`

한 줄에 JSON 요청 하나, 한 줄 JSON 답. 금액은 사이트의 칩 그대로.

```json
{"hole":"AsKd","board":"Qh7c2d","sb":50,"bb":100,"stacks":[20000,20000],"me":1,
 "actions":[{"kind":"raise","to":250},{"kind":"call","to":0}],"hand_id":"h17","time_ms":5000}
```

- `stacks`: 핸드 시작 때 [버튼, BB] 스택. `me`: 0 = 버튼(SB), 1 = BB.
- `actions`: 이 핸드의 액션 순서대로. `to`는 그 액션 뒤 이번 스트리트 총 베팅액 (raise일 때).
- `time_ms`: 이 결정에 쓸 수 있는 시간. 그중 60%만 쓴다.
- 답: `{"kind":"fold|check|call|raise|allin","to":금액,"info":"판단 근거"}`

설정 파일은 일부만 적어도 된다. 예: `{"time_scale":0.5}` (모든 풀이 시간 절반), `{"blueprint_through":3}` (실시간 풀이 끄기).

## 사이트별 실행

| 사이트 | 명령 | 비고 |
|---|---|---|
| Slumbot (무료 실력 측정 상대) | `python3 tools/slumbot.py --hands 1000 --blueprint models/bp_v2_200bb.json.gz` | 200BB. 결과는 `/tmp/slumbot.jsonl`에 핸드별로 |
| Chipzen 원격 봇 | `pip install chipzen-bot` 후 `python3 tools/adapters/chipzen_bot.py --bot-id <봇 id> --token cz_extbot_...` | 내 컴퓨터에서 돌리는 방식. 서버에 올리는 방식(CPU 1/4개, 메모리 512MB)은 엔진이 못 돌아감 |
| ACPC 딜러 프로토콜 (학술 대회) | `python3 tools/adapters/acpc.py <호스트> <포트>` | reverse blinds 헤즈업 노리밋 |

새 사이트는 `tools/adapters/engine.py`의 `Engine.decide(요청)`만 부르면 된다.

## 시험 도구

`solver/target/release/bot-match --hands 1000 --a engine --b bponly --fast --blueprint <파일>`

같은 카드를 자리 바꿔 두 번 치는 방식(운 줄이기). 상대: `engine`, `bponly`(블루프린트만), `caller`(항상 콜), `raiser`(자주 팟 베팅), `equity`(승률만 보고 판단).
`TURN_MS`, `RIVER_MS` 환경변수로 풀이 시간 조절.

### 100BB용 AI 평가 (2026-12-24)
100BB 스택에서 100BB용 AI(3억 회) vs 200BB용 AI(3억 회), 복기 대결 3000판: 100BB용 쪽 +30.8 BB/100 (±44.2).
우세하지만 아직 오차 안이다. 두 모델을 쉼표로 함께 주면 핸드마다 유효 스택에 가까운 쪽을 고른다.

### 상대 레인지 하한 1% → 5% (2026-12-24)
상대 액션 확률을 5% 아래로 내리지 않게 바꾸니 봇끼리 6000판(두 번, 카드 다름)에서 +45 (±50), +69 (±51), 합쳐 약 +57 (±36) BB/100.
레인지를 너무 좁혀서 상대의 드문 패를 '없다'고 보던 실수가 줄어든 것으로 보인다. 기본값을 0.05로 바꿨다.

### 시험했지만 채택 안 한 것 (2026-12-24)
- 레인지 하한 10% vs 5%: 3000판 -34 (±58). 5% 유지.
- 플랍 실시간 풀이 (한 수 6초, `FLOP_MS=6000 --cfg-a '{"flop_blueprint":false}'`) vs 블루프린트: 480판 -120 (±184). 느리고 지는 쪽이라 중단.

### Slumbot, 레인지 하한 5% 버전 (2026-12-25)
4843판: 실제 +18.7 BB/100 (±62.3), 올인 운 뺀 값 +19.3 (±61.1). 이전 버전(1%)의 4967판 -22.4 (±55)보다 약 40 높다 (아직 오차 범위 안).
약 9900판까지 늘린 결과(2026-12-26): 실제 -6 BB/100 (±42), 올인 운 뺀 값 -6 (±42). 초반 +19는 운이었고, Slumbot과 대략 대등한 수준이다.
이전 버전보다 낫다는 근거는 봇끼리 6000판 결과(+57 ±36) 쪽이 더 확실하다.
