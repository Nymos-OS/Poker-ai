from poker_ai.cards import evaluate, hand_category, parse
from poker_ai.cfr import Trainer
from poker_ai.game import ALLIN, CALL, FOLD, POT, new_hand


def h(s):
    return [parse(x) for x in s.split()]


def test_hand_categories():
    assert hand_category(evaluate(h("Ah Kh Qh Jh Th 2c 3d"))) == 8
    assert hand_category(evaluate(h("Ah Ad Ac As 2h 3c 4d"))) == 7
    assert hand_category(evaluate(h("Ah Ad Ac Ks Kh 3c 4d"))) == 6
    assert hand_category(evaluate(h("2h 7h 9h Jh Kh 3c 4d"))) == 5
    assert hand_category(evaluate(h("Ah 2d 3c 4s 5h 9c Jd"))) == 4  # 휠 스트레이트
    assert hand_category(evaluate(h("Ah Ad Ac 7s 2h 3c 9d"))) == 3
    assert hand_category(evaluate(h("Ah Ad Kc Ks 2h 3c 9d"))) == 2
    assert hand_category(evaluate(h("Ah Ad Kc Qs 2h 3c 9d"))) == 1
    assert hand_category(evaluate(h("Ah Jd Kc Qs 2h 3c 9d"))) == 0


def test_kickers_and_ties():
    assert evaluate(h("Ah Ad Kc 7s 2h 3c 9d")) > evaluate(h("Ah Ad Qc 7s 2h 3c 9d"))
    assert evaluate(h("6h 7d 8c 9s Th 2c 2d")) > evaluate(h("5h 6d 7c 8s 9h 2c 2d"))
    assert evaluate(h("Ah Kd Qc Js 9h")) == evaluate(h("As Kc Qd Jh 9c"))


def deck():
    return list(range(52))


def test_fold_preflop():
    s = new_hand(deck()).apply(FOLD)
    assert s.is_terminal() and s.payoff(0) == -1 and s.payoff(1) == 1


def test_limp_check_goes_to_flop():
    s = new_hand(deck()).apply(CALL)
    assert s.street == 0 and s.to_act == 1
    s = s.apply(CALL)
    assert s.street == 1 and s.to_act == 1 and s.pot == 4


def test_allin_call_ends_hand():
    s = new_hand(deck()).apply(ALLIN).apply(CALL)
    assert s.is_terminal() and s.pot == 400
    assert s.payoff(0) == -s.payoff(1)


def test_pot_raise_size():
    s = new_hand(deck())
    # SB 콜 1 후 팟 4 → 팟 레이즈 = 2 + 4 = 6
    assert s.raise_to(POT) == 6


def test_zero_sum_random_play():
    import random
    rng = random.Random(0)
    for _ in range(500):
        d = list(range(52)); rng.shuffle(d)
        s = new_hand(d)
        while not s.is_terminal():
            s = s.apply(rng.choice(s.legal_actions()))
        assert s.payoff(0) + s.payoff(1) == 0
        assert max(s.committed) <= 200


def test_trainer_save_load(tmp_path):
    t = Trainer(seed=0)
    for _ in range(20):
        t.iterate()
    p = tmp_path / "m.pkl.gz"
    t.save(p)
    t2 = Trainer.load(p)
    assert t2.iterations == 20 and len(t2.table) == len(t.table)
