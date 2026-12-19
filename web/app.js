{
// ------------------------------------------------------------ 카드와 핸드 평가 (Python poker_ai/cards.py 와 같은 점수)
const RANKS = '23456789TJQKA', SUITS = 'cdhs', SYM = { c: '♣', d: '♦', h: '♥', s: '♠' };
const CAT = ['하이카드', '원페어', '투페어', '트리플', '스트레이트', '플러시', '풀하우스', '포카드', '스트레이트 플러시'];
const card = s => RANKS.indexOf(s[0]) * 4 + SUITS.indexOf(s[1]);
const handCards = h => [card(h.slice(0, 2)), card(h.slice(2, 4))];
const boardCards = b => { const o = []; for (let i = 0; i < b.length; i += 2) o.push(card(b.slice(i, i + 2))); return o; };
const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const pct = x => `${Math.round(x * 100)}%`;

function straightHigh(mask) {
  const m = (mask << 1) | ((mask >> 12) & 1);
  for (let top = 13; top >= 4; top--) if (((m >> (top - 4)) & 31) === 31) return top - 1;
  return -1;
}
function sc(cat, k) { let s = cat; for (let i = 0; i < 5; i++) s = s * 16 + (k[i] || 0); return s; }
function evaluate(cs) {
  const cnt = new Array(13).fill(0), sm = [0, 0, 0, 0];
  for (const c of cs) { cnt[c >> 2]++; sm[c & 3] |= 1 << (c >> 2); }
  let flush = -1;
  for (const m of sm) {
    let bits = 0; for (let r = 0; r < 13; r++) if (m >> r & 1) bits++;
    if (bits >= 5) {
      const sh = straightHigh(m);
      if (sh >= 0) return sc(8, [sh]);
      const k = []; for (let r = 12; r >= 0 && k.length < 5; r--) if (m >> r & 1) k.push(r);
      flush = sc(5, k); break;
    }
  }
  const by = n => { const o = []; for (let r = 12; r >= 0; r--) if (cnt[r] === n) o.push(r); return o; };
  const q = by(4), t = by(3), p = by(2);
  const rest = ex => { const o = []; for (let r = 12; r >= 0; r--) if (cnt[r] && !ex.includes(r)) o.push(r); return o; };
  if (q.length) return sc(7, [q[0], rest([q[0]])[0]]);
  if (t.length && (t.length > 1 || p.length)) return sc(6, [t[0], Math.max(t.length > 1 ? t[1] : -1, p.length ? p[0] : -1)]);
  if (flush >= 0) return flush;
  let mask = 0; for (let r = 0; r < 13; r++) if (cnt[r]) mask |= 1 << r;
  const sh = straightHigh(mask);
  if (sh >= 0) return sc(4, [sh]);
  if (t.length) return sc(3, [t[0], ...rest([t[0]]).slice(0, 2)]);
  if (p.length > 1) return sc(2, [p[0], p[1], rest([p[0], p[1]])[0]]);
  if (p.length) return sc(1, [p[0], ...rest([p[0]]).slice(0, 3)]);
  return sc(0, rest([]).slice(0, 5));
}
const category = s => Math.floor(s / 1048576);

// ------------------------------------------------------------ 레인지
function parseClasses(text) {
  const out = new Set();
  const cls = (a, b, k) => {
    if (a === b) return [RANKS[a] + RANKS[b]];
    const n = RANKS[a] + RANKS[b];
    return k === 's' ? [n + 's'] : k === 'o' ? [n + 'o'] : [n + 's', n + 'o'];
  };
  const p = t => { const a = RANKS.indexOf(t[0]), b = RANKS.indexOf(t[1]); return [Math.max(a, b), Math.min(a, b), t[2] || '']; };
  for (let tok of text.split(',')) {
    tok = tok.trim().split(':')[0]; if (!tok) continue;
    let names = [];
    if (tok.endsWith('+')) {
      const [a, b, k] = p(tok.slice(0, -1));
      if (a === b) for (let r = a; r < 13; r++) names.push(...cls(r, r));
      else for (let r = b; r < a; r++) names.push(...cls(a, r, k));
    } else if (tok.includes('-')) {
      const [lo, hi] = tok.split('-'); const [a1, a2, k] = p(lo), [b1, b2] = p(hi);
      if (a1 === a2) for (let r = Math.min(a1, b1); r <= Math.max(a1, b1); r++) names.push(...cls(r, r));
      else for (let r = Math.min(a2, b2); r <= Math.max(a2, b2); r++) names.push(...cls(a1, r, k));
    } else { const [a, b, k] = p(tok); names.push(...cls(a, b, k)); }
    names.forEach(n => out.add(n));
  }
  return out;
}
function classCombos(name) {
  const a = RANKS.indexOf(name[0]), b = RANKS.indexOf(name[1]), o = [];
  for (let s1 = 0; s1 < 4; s1++) for (let s2 = 0; s2 < 4; s2++) {
    if (a === b && s1 >= s2) continue;
    if (a !== b && name[2] === 's' && s1 !== s2) continue;
    if (a !== b && name[2] === 'o' && s1 === s2) continue;
    o.push([a * 4 + s1, b * 4 + s2]);
  }
  return o;
}
const combosPct = set => [...set].reduce((s, n) => s + classCombos(n).length, 0) / 1326;

// ------------------------------------------------------------ 확률 계산
function rng() { return Math.random(); }
function sampler(opp) { // opp: [[c1,c2,w]]
  const cum = []; let t = 0; for (const o of opp) { t += o[2]; cum.push(t); }
  return () => { const x = rng() * t; let lo = 0, hi = cum.length - 1; while (lo < hi) { const m = (lo + hi) >> 1; if (cum[m] < x) lo = m + 1; else hi = m; } return opp[lo]; };
}
/** 끝까지 갔을 때 승률 (상대 레인지 무작위 + 남은 보드 무작위) */
function equityVsRange(hole, board, opp, n = 3000) {
  const used = new Set([...hole, ...board]);
  opp = opp.filter(o => !used.has(o[0]) && !used.has(o[1]));
  if (!opp.length) return null;
  const pick = sampler(opp);
  let win = 0;
  for (let i = 0; i < n; i++) {
    const o = pick();
    const dead = new Set([...used, o[0], o[1]]);
    const b = board.slice();
    while (b.length < 5) { const c = (rng() * 52) | 0; if (!dead.has(c)) { dead.add(c); b.push(c); } }
    const x = evaluate([...hole, ...b]), y = evaluate([o[0], o[1], ...b]);
    win += x > y ? 1 : x === y ? 0.5 : 0;
  }
  return win / n;
}
/** 지금 보드에서 상대 레인지 중 이기는/비기는/지는 비율 */
function nowVsRange(hole, board, opp) {
  const used = new Set([...hole, ...board]);
  const me = evaluate([...hole, ...board]);
  let w = 0, t = 0, l = 0;
  for (const o of opp) {
    if (used.has(o[0]) || used.has(o[1])) continue;
    const y = evaluate([o[0], o[1], ...board]);
    if (me > y) w += o[2]; else if (me === y) t += o[2]; else l += o[2];
  }
  const s = w + t + l || 1;
  return [w / s, t / s, l / s];
}
function draws(cs) {
  const sm = [0, 0, 0, 0]; let mask = 0;
  for (const c of cs) { sm[c & 3]++; mask |= 1 << (c >> 2); }
  const fd = sm.some(x => x === 4);
  let oe = false;
  const m = (mask << 1) | ((mask >> 12) & 1);
  for (let lo = 0; lo <= 10; lo++) if (((m >> lo) & 15) === 15 && lo > 0 && lo < 10) oe = true;
  return { fd, oe };
}
/** 상대 레인지를 족보별로 나누기 */
function rangeMix(board, opp, hole) {
  const used = new Set([...hole, ...board]);
  const g = { '투페어 이상': 0, '원페어': 0, '드로우': 0, '아무것도 없음': 0 }; let s = 0;
  for (const o of opp) {
    if (used.has(o[0]) || used.has(o[1])) continue;
    const cs = [o[0], o[1], ...board], c = category(evaluate(cs));
    const k = c >= 2 ? '투페어 이상' : c === 1 ? '원페어' : (board.length < 5 && (draws(cs).fd || draws(cs).oe)) ? '드로우' : '아무것도 없음';
    g[k] += o[2]; s += o[2];
  }
  return Object.entries(g).map(([k, v]) => [k, s ? v / s : 0]);
}
/** 다음 카드로 족보가 좋아지는 카드 수 */
function outs(hole, board) {
  if (board.length >= 5) return 0;
  const used = new Set([...hole, ...board]);
  const now = category(evaluate([...hole, ...board]));
  let n = 0;
  for (let c = 0; c < 52; c++) {
    if (used.has(c)) continue;
    const mine = category(evaluate([...hole, ...board, c]));
    const brd = board.length + 1 >= 5 ? category(evaluate([...board, c])) : -1;
    if (mine > now && mine > brd) n++;
  }
  return n;
}

// ------------------------------------------------------------ 화면 도우미
const $ = id => document.getElementById(id);
function cardHtml(c, big) {
  const s = SUITS[c & 3];
  return `<div class="card${s === 'h' || s === 'd' ? ' red' : ''}${big ? ' big' : ''}">${RANKS[c >> 2] === 'T' ? '10' : RANKS[c >> 2]}<small>${SYM[s]}</small></div>`;
}
const cardsHtml = (cs, big) => `<div class="cards">${cs.map(c => cardHtml(c, big)).join('')}</div>`;
const cardText = c => (RANKS[c >> 2] === 'T' ? '10' : RANKS[c >> 2]) + SYM[SUITS[c & 3]];
function rows(items, hi) {
  return `<div class="rows">${items.map(([k, v], i) => `<div class="row"><span>${esc(k)}</span><div class="track"><div class="fill${i === hi ? ' hi' : ''}" style="width:${(v * 100).toFixed(1)}%"></div></div><b>${pct(v)}</b></div>`).join('')}</div>`;
}
function wtl([w, t, l]) {
  const seg = (v, c, label) => v > 0.005 ? `<span style="width:${v * 100}%;background:${c}">${v > 0.12 ? label + ' ' + pct(v) : ''}</span>` : '';
  return `<div class="bar">${seg(w, 'var(--good)', '이김')}${seg(t, '#8a8f8c', '비김')}${seg(l, 'var(--bad)', '짐')}</div>`;
}

// ------------------------------------------------------------ 점수
const stats = { n: 0, total: 0 };
function addScore(s) {
  stats.n++; stats.total += s;
  $('score').textContent = `푼 문제 ${stats.n}개 · 평균 ${Math.round(stats.total / stats.n)}점`;
}
function gradeOf(probs, i) {
  const p = probs[i], best = Math.max(...probs);
  const label = (p >= 0.35 || p >= best * 0.8) ? 'good' : p >= 0.10 ? 'mixed' : 'bad';
  return { label, score: best ? Math.round(100 * p / best) : 0 };
}
const VERDICT = { good: '좋음', mixed: '괜찮음 (섞어 쓰는 선택)', bad: '실수' };

// ------------------------------------------------------------ 프리플랍
let PRE, EQ, ORDER, OPEN = {}, BB3, BBC;
const POS = ['UTG', 'HJ', 'CO', 'BTN', 'SB'];
const POS_KO = { UTG: 'UTG (얼리)', HJ: '하이잭', CO: '컷오프', BTN: '버튼', SB: '스몰 블라인드', BB: '빅 블라인드' };
const BEHIND = { UTG: 5, HJ: 4, CO: 3, BTN: 2, SB: 1 };

function preQuestion() {
  const open = rng() < 5 / 7;
  const pos = open ? POS[(rng() * 5) | 0] : 'BB';
  const members = open ? OPEN[pos] : new Set([...BB3, ...BBC]);
  let hand;
  if (rng() < 0.7) { // 경계 근처 핸드 위주
    let edge = 0; ORDER.forEach((h, i) => { if (members.has(h)) edge = i; });
    const pool = ORDER.slice(Math.max(0, edge - 36), Math.min(169, edge + 36));
    ORDER.forEach((h, i) => { if (members.has(h) !== (i <= edge)) pool.push(h); });
    hand = pool[(rng() * pool.length) | 0];
  } else hand = ORDER[(rng() * 169) | 0];
  const opts = open ? [['r', '레이즈 2.5BB'], ['f', '폴드']] : [['3', '3벳 11BB'], ['c', '콜'], ['f', '폴드']];
  const ans = open ? (OPEN[pos].has(hand) ? 'r' : 'f') : BB3.has(hand) ? '3' : BBC.has(hand) ? 'c' : 'f';
  // 실제 카드 한 쌍 뽑기
  const combo = classCombos(hand)[(rng() * classCombos(hand).length) | 0];
  return { open, pos, hand, opts, ans, combo };
}

function showPreflop() {
  const q = preQuestion(); cur = { mode: 'preflop', q, done: false };
  $('table').innerHTML = `
    <div class="spot">6인 캐시게임 · 100BB · 블라인드 0.5/1</div>
    <div class="line">${q.open ? `너는 <b>${POS_KO[q.pos]}</b>. 앞사람들이 모두 폴드했어.` : `너는 <b>빅 블라인드</b>. 버튼이 2.5BB로 오픈, 스몰 블라인드는 폴드.`}</div>
    <div><span class="pot"><span class="chip"></span>팟 ${q.open ? '1.5' : '4.0'}BB</span></div>
    ${cardsHtml(q.combo, true)}
    <div class="who">내 핸드: ${esc(q.hand)}</div>`;
  $('actions').innerHTML = q.opts.map(([k, v]) => `<button class="act${k === 'f' ? ' fold' : k === 'c' ? ' call' : ''}" data-k="${k}">${v}</button>`).join('');
  $('result').innerHTML = '';
  const rank = ORDER.indexOf(q.hand) + 1;
  const vsSet = q.open ? BBC : OPEN.BTN;
  const vs = [];
  vsSet.forEach(n => classCombos(n).forEach(c => vs.push([c[0], c[1], 1])));
  const eqVs = equityVsRange(q.combo, [], vs, 2500);
  const myRange = q.open ? OPEN[q.pos] : null;
  $('info').innerHTML = `<h2>고르기 전에 보기</h2>
    <div class="big">${pct(eqVs)}<small>${q.open ? 'BB가 콜하는 핸드들 상대 승률' : '버튼 오픈 범위 상대 승률'}</small></div>
    <h3>핸드 힘</h3>
    ${rows([['랜덤 상대', EQ[q.hand]], [q.open ? 'BB 콜 범위' : '버튼 오픈 범위', eqVs]])}
    <p class="note">${esc(q.hand)}는 169가지 시작 핸드 중 승률 기준 ${rank}번째야.</p>
    <h3>판단 기준</h3>
    <ul class="tips">${q.open
      ? `<li>뒤에 ${BEHIND[q.pos]}명이 남아 있어. 많이 남을수록 더 강한 핸드를 만날 확률이 높아.</li>
         <li>${POS_KO[q.pos]}에서는 보통 전체 핸드의 ${pct(combosPct(myRange))} 정도를 오픈해.</li>
         <li>수딧, 연결된 카드는 승률보다 플레이하기 좋아서 조금 더 넓게 열어.</li>`
      : `<li>콜하려면 1.5BB를 더 내고 5.5BB를 노려. 승률이 21%만 넘어도 팟 오즈상 이득이야.</li>
         <li>버튼은 전체 핸드의 ${pct(combosPct(OPEN.BTN))}를 오픈해서 범위가 넓어.</li>
         <li>3벳은 아주 강한 핸드(밸류)와 A5s 같은 블러프를 섞어.</li>`}</ul>`;
}

function answerPreflop(k) {
  const q = cur.q; if (cur.done) return; cur.done = true;
  const ok = k === q.ans;
  addScore(ok ? 100 : 0);
  const name = o => q.opts.find(x => x[0] === o)[1];
  const grid = [];
  for (let i = 12; i >= 0; i--) for (let j = 12; j >= 0; j--) {
    const n = i === j ? RANKS[i] + RANKS[j] : i > j ? RANKS[i] + RANKS[j] + 's' : RANKS[j] + RANKS[i] + 'o';
    let c = '';
    if (q.open) c = OPEN[q.pos].has(n) ? 'in' : '';
    else c = BB3.has(n) ? 'in3' : BBC.has(n) ? 'in' : '';
    if (n === q.hand) c += ' me';
    grid.push(`<div class="${c}">${n.slice(0, 2)}</div>`);
  }
  $('actions').querySelectorAll('button').forEach(b => b.disabled = true);
  $('result').innerHTML = `<div class="result ${ok ? 'good' : 'bad'}">
    <div class="verdict">${ok ? '정답' : '오답'}</div>
    <div>나: ${name(k)} · 차트: <b>${name(q.ans)}</b></div>
    <h3>${q.open ? POS_KO[q.pos] + ' 오픈 차트' : 'BB 대응 차트 (버튼 오픈 상대)'}</h3>
    <div class="hgrid">${grid.join('')}</div>
    <div class="legend">${q.open ? '<span><i style="background:var(--felt)"></i>레이즈</span>' : '<span><i style="background:var(--accent)"></i>3벳</span><span><i style="background:var(--felt)"></i>콜</span>'}<span><i style="background:#222;outline:2px solid var(--gold)"></i>내 핸드</span><span>위쪽 삼각형 = 수딧, 아래쪽 = 오프수딧</span></div>
    <div class="actions"><button id="next">다음 문제</button></div></div>`;
  $('next').onclick = showPreflop;
}

// ------------------------------------------------------------ 플랍
let SPOTS = [];
const LINE = (path, oop, ip) => path.length ? path.map((a, i) => `${i % 2 ? ip : oop} ${a}`).join(' → ') : '플랍이 깔렸고 네가 먼저 액션해.';

function actionNote(label, node) {
  const nums = label.match(/[\d.]+/g);
  const pot = node.pot;
  const last = node.path[node.path.length - 1] || '';
  const facing = /베팅|레이즈|올인/.test(last) ? parseFloat(last.match(/[\d.]+/)[0]) : 0;
  if (label === '폴드') return '더 잃지 않고 포기';
  if (label === '체크') return '공짜로 다음 카드 보기';
  if (label === '콜') return `승률 ${pct(facing / (pot + facing))} 이상이면 이득`;
  const amt = parseFloat(nums[0]);
  const be = amt / (pot + amt);
  return `상대가 ${pct(be)} 이상 접으면 블러프로도 이득`;
}

function showFlop() {
  if (!SPOTS.length) { $('table').innerHTML = '<div class="line">플랍 데이터를 못 불러왔어.</div>'; return; }
  const spot = SPOTS[(rng() * SPOTS.length) | 0];
  const ws = spot.nodes.map((_, i) => i === 0 ? 0.15 : 1);
  let x = rng() * ws.reduce((a, b) => a + b, 0), ni = 0;
  while (x > ws[ni]) { x -= ws[ni]; ni++; }
  const node = spot.nodes[ni];
  const pickH = sampler(node.hands.map(h => [h, 0, h[1]]));
  const h = pickH()[0];
  const me = node.player === 'OOP' ? spot.oop : spot.ip;
  const hole = handCards(h[0]), board = boardCards(spot.board);
  const opp = node.opp.map(([hh, w]) => { const c = handCards(hh); return [c[0], c[1], w]; });
  cur = { mode: 'flop', spot, node, h, hole, board, opp, me, done: false };
  $('table').innerHTML = `
    <div class="spot">${esc(spot.name)} · ${esc(spot.desc)}</div>
    ${cardsHtml(board)}
    <div><span class="pot"><span class="chip"></span>팟 ${node.pot.toFixed(1)}BB</span></div>
    <div class="line">${esc(LINE(node.path, spot.oop, spot.ip))}</div>
    ${cardsHtml(hole, true)}
    <div class="who">너는 <b>${esc(me)}</b> (${node.player === 'OOP' ? '먼저 액션하는 자리' : '나중에 액션하는 자리'})</div>`;
  $('actions').innerHTML = node.actions.map((a, i) => `<button class="act${a === '폴드' ? ' fold' : a === '콜' || a === '체크' ? ' call' : ''}" data-k="${i}">${esc(a)}</button>`).join('');
  $('result').innerHTML = '';
  const eq = equityVsRange(hole, board, opp, 4000);
  const now = nowVsRange(hole, board, opp);
  const mix = rangeMix(board, opp, hole);
  const o = outs(hole, board);
  const made = CAT[category(evaluate([...hole, ...board]))];
  const dr = draws([...hole, ...board]);
  const drawTxt = [dr.fd && '플러시 드로우', dr.oe && '양방 스트레이트 드로우'].filter(Boolean).join(', ');
  const opponent = node.player === 'OOP' ? spot.ip : spot.oop;
  $('info').innerHTML = `<h2>고르기 전에 보기</h2>
    <div class="big">${pct(eq)}<small>${esc(opponent)} 레인지 상대 승률 (리버까지)</small></div>
    <p class="note">지금 내 핸드: ${made}${drawTxt ? ', ' + drawTxt : ''}</p>
    <h3>지금 이 순간, ${esc(opponent)}가 들고 있을 핸드들과 비교</h3>
    ${wtl(now)}
    <h3>${esc(opponent)} 레인지 구성</h3>
    ${rows(mix)}
    <h3>다음 카드</h3>
    <p class="note">족보가 좋아지는 카드 ${o}장 · 턴에 ${pct(o / 47)}, 리버까지 ${pct(1 - (1 - o / 47) * (1 - o / 46))}</p>
    <h3>액션별 기준</h3>
    ${node.actions.map(a => `<div class="row" style="grid-template-columns:7.5em minmax(0,1fr)"><span>${esc(a)}</span><span class="note">${esc(actionNote(a, node))}</span></div>`).join('')}
    <div id="peekbox"></div>`;
  renderPeek();
}

function renderPeek() {
  const box = $('peekbox'); if (!box || cur.mode !== 'flop') return;
  box.innerHTML = $('peek').checked && !cur.done ? `<h3>AI(솔버) 추천</h3>${rows(cur.node.actions.map((a, i) => [a, cur.h[2][i]]))}` : '';
}

function answerFlop(i) {
  if (cur.done) return; cur.done = true;
  const { node, h, spot } = cur;
  const probs = h[2];
  const g = gradeOf(probs, i);
  addScore(g.score);
  const best = probs.indexOf(Math.max(...probs));
  const kind = h[0][0] + h[0][2];
  const similar = node.hands.filter(x => x[0][0] + x[0][2] === kind && x[0] !== h[0]).slice(0, 5);
  $('actions').querySelectorAll('button').forEach(b => b.disabled = true);
  renderPeek();
  $('result').innerHTML = `<div class="result ${g.label}">
    <div class="verdict">${VERDICT[g.label]} · ${g.score}점</div>
    <div>나: ${esc(node.actions[i])} · 솔버 최선: <b>${esc(node.actions[best])}</b> ${pct(probs[best])}</div>
    <h3>이 핸드의 솔버 전략</h3>${rows(node.actions.map((a, k) => [a, probs[k]]), i)}
    <h3>${esc(cur.me)} 레인지 전체로는</h3>${rows(node.actions.map((a, k) => [a, node.summary[k]]))}
    ${similar.length ? `<h3>같은 종류 다른 무늬</h3><p class="note">${similar.map(x => {
      const b = x[2].indexOf(Math.max(...x[2]));
      return `${handCards(x[0]).map(cardText).join(' ')}: ${esc(node.actions[b])} ${pct(x[2][b])}`;
    }).join(' · ')}</p>` : ''}
    <p class="note">솔버 정답은 비율로 섞어 쓰는 전략이야. 35% 이상 고르는 선택이면 좋음, 10% 이상이면 섞어 쓰는 선택으로 봐. 이 스팟 오차는 팟의 ${spot.expl}%.</p>
    <div class="actions"><button id="next">다음 문제</button></div></div>`;
  $('next').onclick = showFlop;
}

// ------------------------------------------------------------ 스터디
const ACOLOR = a => a === '폴드' ? '#5b7fa6' : a === '체크' || a === '콜' ? '#2f9e5b' : a.startsWith('베팅') ? '#e8743b' : a.startsWith('레이즈') ? '#d64045' : '#7a1f2b';
const study = { s: 0, n: 0, cls: null };
const clsOf = h => { const a = h[0], b = h[2]; return a === b ? a + b : a + b + (h[1] === h[3] ? 's' : 'o'); };
const stackHtml = (actions, probs) => `<div class="stack">${actions.map((a, i) => `<span style="width:${probs[i] * 100}%;background:${ACOLOR(a)}" title="${esc(a)} ${pct(probs[i])}"></span>`).join('')}</div>`;
const miniCard = c => { const s = SUITS[c & 3]; return `<span class="mini${s === 'h' || s === 'd' ? ' red' : ''}">${RANKS[c >> 2] === 'T' ? '10' : RANKS[c >> 2]}${SYM[s]}</span>`; };

function showStudy() {
  const spot = SPOTS[study.s], node = spot.nodes[study.n];
  $('boards').innerHTML = SPOTS.map((sp, i) => `<button data-s="${i}" aria-pressed="${i === study.s}" title="${esc(sp.desc)}">${boardCards(sp.board).map(miniCard).join('')}</button>`).join('');
  const names = ['BB 첫 액션', 'BB 체크 → BTN', 'BB 체크 → BTN 베팅 → BB'];
  $('lines').innerHTML = spot.nodes.map((n, i) => `<button data-n="${i}" aria-pressed="${i === study.n}">${esc(names[i] || n.path.join(' → '))}</button>`).join('');
  // 핸드 종류별로 모으기
  const agg = {};
  for (const h of node.hands) {
    const c = clsOf(h[0]);
    const g = agg[c] || (agg[c] = { w: 0, p: node.actions.map(() => 0), hands: [] });
    g.w += h[1]; h[2].forEach((p, i) => g.p[i] += p * h[1]); g.hands.push(h);
  }
  const cells = [];
  for (let i = 12; i >= 0; i--) for (let j = 12; j >= 0; j--) {
    const n = i === j ? RANKS[i] + RANKS[j] : i > j ? RANKS[i] + RANKS[j] + 's' : RANKS[j] + RANKS[i] + 'o';
    const g = agg[n];
    if (!g || g.w < 1e-3) { cells.push(`<button class="empty" data-c="${n}">${n.slice(0, 2)}</button>`); continue; }
    const probs = g.p.map(x => x / g.w);
    let acc = 0;
    const stops = node.actions.map((a, k) => { const from = acc; acc += probs[k] * 100; return `${ACOLOR(a)} ${from}% ${acc}%`; }).join(',');
    cells.push(`<button data-c="${n}" class="${n === study.cls ? 'sel' : ''}" style="background:linear-gradient(to top,${stops})" title="${n}">${n.slice(0, 2)}</button>`);
  }
  $('matrix').innerHTML = cells.join('');
  $('mlegend').innerHTML = node.actions.map(a => `<span><i style="background:${ACOLOR(a)}"></i>${esc(a)}</span>`).join('') + '<span>빈 칸 = 이 상황에서 들고 있지 않은 핸드 · 위쪽 삼각형 수딧, 아래쪽 오프수딧</span>';
  const who = node.player === 'OOP' ? spot.oop : spot.ip;
  let html = `<h2>${esc(who)} 차례 · 팟 ${node.pot.toFixed(1)}BB</h2>
    <p class="note">${esc(spot.name)} · ${esc(spot.desc)} · ${esc(LINE(node.path, spot.oop, spot.ip))}</p>
    <h3>레인지 전체 전략</h3>${stackHtml(node.actions, node.summary)}
    ${rows(node.actions.map((a, i) => [a, node.summary[i]]))}`;
  if (study.cls && agg[study.cls]) {
    const g = agg[study.cls];
    const opp = node.opp.map(([hh, w]) => { const c = handCards(hh); return [c[0], c[1], w]; });
    const board = boardCards(spot.board);
    html += `<h3>${esc(study.cls)} 무늬별 (승률은 상대 레인지 기준)</h3><div class="combos">${g.hands.map(h => {
      const hc = handCards(h[0]);
      const eq = equityVsRange(hc, board, opp, 1200);
      return `<div class="combo"><span>${hc.map(miniCard).join('')}</span>${stackHtml(node.actions, h[2])}<b>${pct(eq)}</b></div>`;
    }).join('')}</div>
    <p class="note">막대 색은 표 아래 범례와 같아. 오른쪽 숫자는 그 핸드의 상대 레인지 대비 승률이야.</p>`;
  } else html += `<p class="note">표에서 핸드를 누르면 무늬별 전략과 상대 레인지 대비 승률이 나와.</p>`;
  html += `<p class="note">이 스팟 솔버 오차: 팟의 ${spot.expl}%</p>`;
  $('sinfo').innerHTML = html;
}
$('boards').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.s = +b.dataset.s; study.cls = null; showStudy(); } });
$('lines').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.n = +b.dataset.n; showStudy(); } });
$('matrix').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.cls = b.dataset.c; showStudy(); } });

// ------------------------------------------------------------ 라우팅
let cur = null;
function route() {
  const mode = location.hash === '#flop' ? 'flop' : location.hash === '#preflop' ? 'preflop' : 'study';
  $('study').hidden = mode !== 'study';
  $('practice').hidden = mode === 'study';
  for (const m of ['study', 'preflop', 'flop']) {
    if (m === mode) $('nav-' + m).setAttribute('aria-current', 'page'); else $('nav-' + m).removeAttribute('aria-current');
  }
  document.querySelector('.toggle').style.display = mode === 'flop' ? '' : 'none';
  if (mode === 'study') { study.n = Math.min(study.n, SPOTS[study.s].nodes.length - 1); return showStudy(); }
  (mode === 'flop' ? showFlop : showPreflop)();
}
$('actions').addEventListener('click', e => {
  const b = e.target.closest('button[data-k]'); if (!b || !cur) return;
  if (cur.mode === 'preflop') answerPreflop(b.dataset.k); else answerFlop(+b.dataset.k);
});
$('peek').addEventListener('change', renderPeek);
addEventListener('hashchange', route);

Promise.all([fetch('data/preflop.json').then(r => r.json()), fetch('data/spots.json').then(r => r.json())])
  .then(([pre, spots]) => {
    PRE = pre; EQ = pre.equity; ORDER = Object.keys(EQ);
    for (const p of POS) OPEN[p] = parseClasses(pre.chart.open[p]);
    BB3 = parseClasses(pre.chart.bb_vs_btn['3bet']); BBC = parseClasses(pre.chart.bb_vs_btn.call);
    SPOTS = spots;
    route();
  })
  .catch(err => { $('table').innerHTML = `<div class="line">데이터를 못 불러왔어: ${esc(err.message)}</div>`; });
}
