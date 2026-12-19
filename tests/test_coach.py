from poker_ai.cards import parse
from poker_ai.coach import GOOD, MISTAKE, MIXED, Session, Decision, analyze, explain, grade
from poker_ai.game import new_hand


def test_grade_labels():
    acts = ["f", "c", "h"]
    assert grade(acts, [0.1, 0.2, 0.7], "h").label == GOOD
    assert grade(acts, [0.1, 0.2, 0.7], "c").label == MIXED
    assert grade(acts, [0.05, 0.25, 0.7], "f").label == MISTAKE
    assert grade(acts, [0.4, 0.2, 0.4], "f").score == 100


def test_analyze_draws():
    hole = (parse("Ah"), parse("Kh"))
    board = (parse("Qh"), parse("7h"), parse("2c"))
    info = analyze(hole, board)
    assert info.made == "하이카드"
    assert any("플러시 드로우(9장)" in d for d in info.draws)
    pre = analyze((parse("As"), parse("Ad")), ())
    assert pre.preflop_rank == 1


def test_explain_runs():
    s = new_hand(list(range(52)))
    info = analyze(s.hole[0], ())
    lines = explain(s, info, s.legal_actions(), [0.1, 0.2, 0.5, 0.1, 0.1])
    assert any("팟 오즈" in l for l in lines)


def test_summary():
    ses = Session()
    ses.add(Decision(1, "플랍", "AhKh", "", "체크 상황", "체크", "베팅", MISTAKE, 10))
    out = ses.summary()
    assert "실수 1" in out[0]
