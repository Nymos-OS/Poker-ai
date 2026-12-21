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


// ------------------------------------------------------------ 라벨, 핸드 분류
/** "베팅 1.8 (33%)" → "베팅 33%", "레이즈 6.1" → "레이즈" */
const shortA = a => a.replace(/^베팅 [\d.]+ \((\d+)%\)$/, '베팅 $1%').replace(/^(레이즈|올인) [\d.]+$/, '$1');
/** 화면용: 금액에 BB 붙이기 */
const showA = a => a.replace(/^(베팅|레이즈|올인) ([\d.]+)/, '$1 $2BB');
const ACOLOR = a => a === '폴드' ? '#5b7fa6' : a === '체크' || a === '콜' ? '#2f9e5b' : a.startsWith('베팅') ? '#e8743b' : a.startsWith('레이즈') ? '#d64045' : '#7a1f2b';
const whoOf = (spot, node) => node.player === 'OOP' ? spot.oop : spot.ip;
/** 라인 이름 = 스팟이 달라도 같은 상황이면 같은 이름 (분석에서 묶는 기준) */
function lineName(spot, node) {
  const who = whoOf(spot, node);
  const st = ['', '턴: ', '리버: '][boardCards(spot.board).length - 3];
  if (!node.path.length) return `${st}${who} 첫 액션`;
  return st + node.path.map((a, i) => `${i % 2 ? spot.ip : spot.oop} ${shortA(a)}`).join(' → ') + ` → ${who}`;
}
const LINE = (spot, node) => node.path.length ? node.path.map((a, i) => `${i % 2 ? spot.ip : spot.oop} ${showA(a)}`).join(' → ') : `${['플랍이', '턴이', '리버가'][boardCards(spot.board).length - 3]} 깔렸고 ${spot.oop}가 먼저 액션해.`;

const HCLASSES = ['트립스 이상', '투페어', '오버페어', '탑페어', '미들 페어', '약한 페어', '드로우', '에어'];
/** 보드 대비 내 핸드 분류 */
function handClass(hole, board) {
  const c = category(evaluate([...hole, ...board])), bc = category(evaluate(board));
  if (c >= 3 && c > bc) return '트립스 이상';
  if (c === 2 && bc === 0) return '투페어';
  const r1 = hole[0] >> 2, r2 = hole[1] >> 2;
  const br = [...new Set(board.map(x => x >> 2))].sort((a, b) => b - a);
  if (r1 === r2 && !br.includes(r1)) {
    if (r1 > br[0]) return '오버페어';
    return r1 > br[br.length - 1] ? '미들 페어' : '약한 페어';
  }
  const hit = [r1, r2].filter(r => br.includes(r));
  if (hit.length) {
    const i = br.indexOf(Math.max(...hit));
    return i === 0 ? '탑페어' : i === 1 && br.length > 2 ? '미들 페어' : '약한 페어';
  }
  if (board.length >= 5) return '에어';
  const d = draws([...hole, ...board]);
  return d.fd || d.oe ? '드로우' : '에어';
}
const evTotal = h => h[3].length ? h[2].reduce((s, p, i) => s + p * h[3][i], 0) : 0;

// ------------------------------------------------------------ 채점 (EV 손실)
const GRADES = [
  { k: 'best', name: '최선', max: 1, color: '#2f9e5b' },
  { k: 'good', name: '좋음', max: 3, color: '#7cb342' },
  { k: 'inacc', name: '부정확', max: 8, color: '#d9a400' },
  { k: 'mistake', name: '실수', max: 20, color: '#e8743b' },
  { k: 'blunder', name: '큰 실수', max: Infinity, color: '#d64045' },
];
const GRADE = Object.fromEntries(GRADES.map(g => [g.k, g]));
/** h = [hand, weight, strategy, ev]. 손실은 BB, 팟 대비 %. 솔버가 20% 이상 쓰는 액션은 손실 0으로 본다 (이론상 EV가 같음). */
function gradeEV(h, i, pot) {
  const ev = h[3], best = Math.max(...ev);
  const loss = h[2][i] >= 0.2 ? 0 : Math.max(0, best - ev[i]);
  const lp = loss / pot * 100;
  return { g: GRADES.find(g => lp <= g.max), loss, lp, score: Math.round(100 * Math.exp(-lp / 12)) };
}

// ------------------------------------------------------------ 기록 저장 (로그인하면 계정에, 아니면 이 브라우저에)
const store = {
  recs: [], db: null, uid: null, saving: false, dirty: new Set(),
  key: 'poker-gto-history-v1',
  async init() {
    try { this.recs = JSON.parse(localStorage.getItem(this.key) || '[]'); } catch { this.recs = []; }
    try {
      if (!window.claude) return;
      const [db, user] = await Promise.all([claude.use('db'), claude.use('user')]);
      if (!db || !user) return;
      const uid = await user.id(); if (!uid) return;
      const snap = await db.collection('data/users/' + uid).get();
      if (snap.metadata && snap.metadata.fromCache) { /* 캐시만 있으면 합치기만 */ }
      const remote = [];
      snap.docs.forEach(d => { const v = d.data(); if (Array.isArray(v.recs)) remote.push(...v.recs); });
      const seen = new Set(remote.map(r => r.t));
      const local = this.recs.filter(r => !seen.has(r.t));
      this.db = db; this.uid = uid;
      this.recs = [...remote, ...local].sort((a, b) => a.t - b.t);
      local.forEach(r => this.dirty.add(this.day(r.t)));
      this.flush();
      if (location.hash === '#analyze') showAnalyze();
    } catch (e) { console.log('기록 동기화 안 됨', e); }
  },
  day: t => 'd' + new Date(t).toISOString().slice(0, 10).replace(/-/g, ''),
  add(r) {
    this.recs.push(r);
    if (this.recs.length > 5000) this.recs.splice(0, this.recs.length - 5000);
    try { localStorage.setItem(this.key, JSON.stringify(this.recs)); } catch { }
    this.dirty.add(this.day(r.t)); this.flush();
  },
  async flush() {
    if (!this.db || this.saving || !this.dirty.size) return;
    this.saving = true;
    try {
      while (this.dirty.size) {
        const d = [...this.dirty][0]; this.dirty.delete(d);
        const recs = this.recs.filter(r => this.day(r.t) === d).slice(-800);
        await this.db.doc(`data/users/${this.uid}/${d}`).set({ recs });
      }
    } catch (e) { console.log('저장 실패', e); }
    this.saving = false;
  },
  async clear() {
    const days = [...new Set(this.recs.map(r => this.day(r.t)))];
    this.recs = []; this.dirty.clear();
    try { localStorage.removeItem(this.key); } catch { }
    if (this.db) for (const d of days) { try { await this.db.doc(`data/users/${this.uid}/${d}`).delete(); } catch { } }
  },
};

// ------------------------------------------------------------ 점수 (이번 접속)
const stats = { n: 0, total: 0 };
function addScore(s) {
  stats.n++; stats.total += s;
  $('score').textContent = `이번에 푼 문제 ${stats.n}개 · GTO 점수 ${Math.round(stats.total / stats.n)}`;
}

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
  const combo = classCombos(hand)[(rng() * classCombos(hand).length) | 0];
  return { open, pos, hand, opts, ans, combo };
}

function showPreflop() {
  const q = preQuestion(); cur = { mode: 'preflop', q, done: false };
  $('drill').innerHTML = '';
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
  store.add({ t: Date.now(), m: 'p', pos: q.pos, h: q.hand, a: name(k), ans: name(q.ans), ok });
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
  $('result').innerHTML = `<div class="result ${ok ? 'best' : 'blunder'}">
    <div class="verdict">${ok ? '정답' : '오답'}</div>
    <div>나: ${name(k)} · 차트: <b>${name(q.ans)}</b></div>
    <h3>${q.open ? POS_KO[q.pos] + ' 오픈 차트' : 'BB 대응 차트 (버튼 오픈 상대)'}</h3>
    <div class="hgrid">${grid.join('')}</div>
    <div class="legend">${q.open ? '<span><i style="background:var(--felt)"></i>레이즈</span>' : '<span><i style="background:var(--accent)"></i>3벳</span><span><i style="background:var(--felt)"></i>콜</span>'}<span><i style="background:#222;outline:2px solid var(--gold)"></i>내 핸드</span><span>위쪽 삼각형 = 수딧, 아래쪽 = 오프수딧</span></div>
    <div class="actions"><button id="next">다음 문제</button></div></div>`;
  $('next').onclick = showPreflop;
}

// ------------------------------------------------------------ 플랍 연습
let SPOTS = [];
/** 연습 범위: board(보드 문자열), line(라인 이름), cls(핸드 분류), exact({board, path, hand}) */
const drill = { board: '', line: '', cls: '', exact: null };
const keyOf = sp => sp.key || sp.board;
/** 연습 범위: 보드를 고르지 않으면 플랍 라이브러리, 고르면 그 스팟 (직접 푼 턴·리버 포함) */
const pool = () => drill.board ? [...SPOTS, ...LIVE].filter(sp => keyOf(sp) === drill.board) : SPOTS;

function actionNote(label, node) {
  const pot = node.pot;
  const last = node.path[node.path.length - 1] || '';
  const facing = /베팅|레이즈|올인/.test(last) ? parseFloat(last.match(/[\d.]+/)[0]) : 0;
  if (label === '폴드') return '더 잃지 않고 포기';
  if (label === '체크') return '공짜로 다음 카드 보기';
  if (label === '콜') return `승률 ${pct(facing / (pot + facing))} 이상이면 이득`;
  const amt = parseFloat(label.match(/[\d.]+/)[0]);
  return `상대가 ${pct(amt / (pot + amt))} 이상 접으면 블러프로도 이득`;
}

function drillBar(retry) {
  if (drill.board && !pool().length) drill.board = '';
  const lines = [...new Set(pool().flatMap(sp => sp.nodes.map(n => lineName(sp, n))))];
  if (drill.line && !lines.includes(drill.line)) drill.line = '';
  const opt = (v, label, sel) => `<option value="${esc(v)}"${v === sel ? ' selected' : ''}>${esc(label)}</option>`;
  $('drill').innerHTML = `
    <label>보드 <select id="d-board">${opt('', '전체 보드', drill.board)}<optgroup label="플랍 라이브러리">${SPOTS.map(sp => opt(sp.board, `${boardCards(sp.board).map(cardText).join(' ')} · ${sp.desc}`, drill.board)).join('')}</optgroup>${LIVE.length ? `<optgroup label="직접 푼 턴·리버">${LIVE.map(sp => opt(sp.key, `${boardCards(sp.board).map(cardText).join(' ')} · ${sp.desc.split(' → ').slice(-2).join(' → ')}`, drill.board)).join('')}</optgroup>` : ''}</select></label>
    <label>상황 <select id="d-line">${opt('', '전체 상황', drill.line)}${lines.map(l => opt(l, l, drill.line)).join('')}</select></label>
    <label>핸드 <select id="d-cls">${opt('', '전체 핸드', drill.cls)}${HCLASSES.map(c => opt(c, c, drill.cls)).join('')}</select></label>
    ${retry ? '<span class="chip-note">틀렸던 문제 다시 풀기</span>' : ''}`;
}
$('drill').addEventListener('change', e => {
  const id = e.target.id; if (!id) return;
  drill[id.slice(2)] = e.target.value; drill.exact = null; showFlop();
});

/** 조건에 맞는 문제 하나 뽑기: [spot, node, hand] */
function pickFlop() {
  if (drill.exact) {
    const sp = [...SPOTS, ...LIVE].find(s => s.board === drill.exact.board);
    const nd = sp && sp.nodes.find(n => n.path.join('|') === drill.exact.path);
    const h = nd && nd.hands.find(x => x[0] === drill.exact.hand);
    drill.exact = null;
    if (h) return [sp, nd, h];
  }
  const cand = [];
  for (const sp of pool()) {
    const board = boardCards(sp.board);
    for (const nd of sp.nodes) {
      if (drill.line && lineName(sp, nd) !== drill.line) continue;
      const hs = drill.cls ? nd.hands.filter(h => handClass(handCards(h[0]), board) === drill.cls) : nd.hands;
      if (!hs.length) continue;
      // 자주 나오는 상황일수록 자주. 첫 액션은 대부분 체크라 조금 덜.
      cand.push([sp, nd, hs, (nd.path.length ? 1 : 0.5) * Math.sqrt(nd.reach || 1)]);
    }
  }
  if (!cand.length) return null;
  const [sp, nd, hs] = sampler(cand.map(c => [c, 0, c[3]]))()[0];
  return [sp, nd, sampler(hs.map(h => [h, 0, h[1]]))()[0]];
}

function showFlop() {
  if (!SPOTS.length) { $('table').innerHTML = '<div class="line">플랍 데이터를 못 불러왔어.</div>'; return; }
  const retry = !!drill.exact;
  const pick = pickFlop();
  drillBar(retry);
  if (!pick) {
    $('table').innerHTML = '<div class="line">이 조건에 맞는 문제가 없어. 조건을 바꿔줘.</div>';
    $('actions').innerHTML = ''; $('result').innerHTML = ''; $('info').innerHTML = '';
    return;
  }
  const [spot, node, h] = pick;
  const me = whoOf(spot, node);
  const hole = handCards(h[0]), board = boardCards(spot.board);
  const opp = node.opp.map(([hh, w]) => { const c = handCards(hh); return [c[0], c[1], w]; });
  cur = { mode: 'flop', spot, node, h, hole, board, opp, me, done: false };
  $('table').innerHTML = `
    <div class="spot">${esc(spot.name)} · ${esc(spot.desc)}</div>
    ${cardsHtml(board)}
    <div><span class="pot"><span class="chip"></span>팟 ${node.pot.toFixed(1)}BB</span></div>
    <div class="line">${esc(LINE(spot, node))}</div>
    ${cardsHtml(hole, true)}
    <div class="who">너는 <b>${esc(me)}</b> (${node.player === 'OOP' ? '먼저 액션하는 자리' : '나중에 액션하는 자리'})</div>`;
  $('actions').innerHTML = node.actions.map((a, i) => `<button class="act${a === '폴드' ? ' fold' : a === '콜' || a === '체크' ? ' call' : ''}" data-k="${i}">${esc(showA(a))}</button>`).join('');
  $('result').innerHTML = '';
  const eq = equityVsRange(hole, board, opp, 4000);
  const now = nowVsRange(hole, board, opp);
  const mix = rangeMix(board, opp, hole);
  const o = outs(hole, board);
  const opponent = node.player === 'OOP' ? spot.ip : spot.oop;
  $('info').innerHTML = `<h2>고르기 전에 보기</h2>
    <div class="big">${pct(eq)}<small>${esc(opponent)} 레인지 상대 승률${board.length < 5 ? ' (리버까지)' : ''}</small></div>
    <p class="note">지금 내 핸드: <b>${handClass(hole, board)}</b> (${CAT[category(evaluate([...hole, ...board]))]})</p>
    <h3>지금 이 순간, ${esc(opponent)}가 들고 있을 핸드들과 비교</h3>
    ${wtl(now)}
    <h3>${esc(opponent)} 레인지 구성</h3>
    ${rows(mix)}
    ${board.length >= 5 ? '' : board.length === 4 ? `<h3>리버 카드</h3><p class="note">족보가 좋아지는 카드 ${o}장 · 리버에 ${pct(o / 46)}</p>` : `<h3>다음 카드</h3>
    <p class="note">족보가 좋아지는 카드 ${o}장 · 턴에 ${pct(o / 47)}, 리버까지 ${pct(1 - (1 - o / 47) * (1 - o / 46))}</p>`}
    <h3>액션별 기준</h3>
    ${node.actions.map(a => `<div class="row" style="grid-template-columns:7.5em minmax(0,1fr)"><span>${esc(showA(a))}</span><span class="note">${esc(actionNote(a, node))}</span></div>`).join('')}
    <div id="peekbox"></div>`;
  renderPeek();
}

function renderPeek() {
  const box = $('peekbox'); if (!box || !cur || cur.mode !== 'flop') return;
  box.innerHTML = $('peek').checked && !cur.done ? `<h3>AI(솔버) 추천</h3>${rows(cur.node.actions.map((a, i) => [showA(a), cur.h[2][i]]))}` : '';
}

/** 액션별 비율·EV·손실 표 */
function evTable(actions, h, chosen, pot) {
  const best = Math.max(...h[3]);
  return `<table class="evt"><thead><tr><th>액션</th><th>솔버 비율</th><th>EV</th><th>손실</th></tr></thead><tbody>${actions.map((a, k) => {
    const loss = best - h[3][k];
    return `<tr class="${k === chosen ? 'me' : ''}"><td><i style="background:${ACOLOR(a)}"></i>${esc(showA(a))}</td><td><div class="track"><div class="fill" style="width:${h[2][k] * 100}%;background:${ACOLOR(a)}"></div></div>${pct(h[2][k])}</td><td>${h[3][k].toFixed(2)}</td><td>${loss < 0.005 ? '-' : '−' + loss.toFixed(2)}<small>${loss < 0.005 ? '' : ` (${(loss / pot * 100).toFixed(1)}%)`}</small></td></tr>`;
  }).join('')}</tbody></table>`;
}

function answerFlop(i) {
  if (cur.done) return; cur.done = true;
  const { node, h, spot, hole, board } = cur;
  const r = gradeEV(h, i, node.pot);
  addScore(r.score);
  const cls = handClass(hole, board);
  const bestI = h[3].indexOf(Math.max(...h[3]));
  store.add({
    t: Date.now(), m: 'f', b: spot.board, p: node.path.join('|'), ln: lineName(spot, node), h: h[0], c: cls,
    A: node.actions.map(shortA), ai: i, f: h[2], l: +r.loss.toFixed(3), lp: +r.lp.toFixed(2), s: r.score, g: r.g.k,
  });
  const kind = h[0][0] + h[0][2];
  const similar = node.hands.filter(x => x[0][0] + x[0][2] === kind && x[0] !== h[0]).slice(0, 5);
  $('actions').querySelectorAll('button').forEach(b => b.disabled = true);
  renderPeek();
  $('result').innerHTML = `<div class="result ${r.g.k}">
    <div class="verdict" style="color:${r.g.color}">${r.g.name} · GTO 점수 ${r.score}</div>
    <div>나: ${esc(showA(node.actions[i]))}${r.loss > 0 ? ` · EV ${r.loss.toFixed(2)}BB 손해 (팟의 ${r.lp.toFixed(1)}%)` : ' · EV 손해 없음'} · 가장 EV 높은 선택: <b>${esc(showA(node.actions[bestI]))}</b></div>
    <h3>이 핸드의 액션별 비율과 EV (BB)</h3>${evTable(node.actions, h, i, node.pot)}
    <h3>${esc(cur.me)} 레인지 전체로는</h3>${stackHtml(node.actions, node.summary)}${rows(node.actions.map((a, k) => [showA(a), node.summary[k]]))}
    ${similar.length ? `<h3>같은 종류 다른 무늬</h3><p class="note">${similar.map(x => {
      const b = x[2].indexOf(Math.max(...x[2]));
      return `${handCards(x[0]).map(cardText).join(' ')}: ${esc(showA(node.actions[b]))} ${pct(x[2][b])}`;
    }).join(' · ')}</p>` : ''}
    <p class="note">EV는 이 플랍에서 이 핸드로 앞으로 가져갈 칩의 기대값이야 (지금 폴드 = 0). 솔버가 20% 이상 쓰는 액션은 손해 0으로 쳐. 손해가 팟의 1% 이하면 최선, 3% 이하 좋음, 8% 이하 부정확, 20% 이하 실수, 그 위는 큰 실수. 이 보드 솔버 오차는 팟의 ${spot.expl}%.</p>
    <div class="actions"><button id="next">다음 문제</button><a class="btn" href="#study" id="tostudy">이 상황 스터디에서 보기</a></div></div>`;
  $('next').onclick = showFlop;
  $('tostudy').onclick = () => { study.mode = 'lib'; study.s = SPOTS.indexOf(spot); study.n = spot.nodes.indexOf(node); study.cls = clsOf(h[0]); study.hc = ''; };
}

// ------------------------------------------------------------ 스터디
const study = { s: 0, n: 0, cls: null, view: 'strategy', hc: '', mode: 'lib' };
const LIVE = [];
const curList = () => study.mode === 'live' ? LIVE : SPOTS;
const clsOf = h => { const a = h[0], b = h[2]; return a === b ? a + b : a + b + (h[1] === h[3] ? 's' : 'o'); };
const stackHtml = (actions, probs) => `<div class="stack">${actions.map((a, i) => `<span style="width:${probs[i] * 100}%;background:${ACOLOR(a)}" title="${esc(showA(a))} ${pct(probs[i])}"></span>`).join('')}</div>`;
const miniCard = c => { const s = SUITS[c & 3]; return `<span class="mini${s === 'h' || s === 'd' ? ' red' : ''}">${RANKS[c >> 2] === 'T' ? '10' : RANKS[c >> 2]}${SYM[s]}</span>`; };
/** EV를 팟 대비로 색칠: 0 빨강 → 팟 절반 노랑 → 팟 이상 초록 */
function evColor(ev, pot) {
  const t = Math.max(0, Math.min(1, ev / pot));
  const hue = t * 130;
  return `hsl(${hue} 62% 40%)`;
}

function aggregate(node, board, filter) {
  const agg = {};
  for (const h of node.hands) {
    if (filter && !filter(h)) continue;
    const c = clsOf(h[0]);
    const g = agg[c] || (agg[c] = { w: 0, p: node.actions.map(() => 0), ev: 0, hands: [] });
    g.w += h[1]; h[2].forEach((p, i) => g.p[i] += p * h[1]); g.ev += evTotal(h) * h[1]; g.hands.push(h);
  }
  return agg;
}

function showStudy() {
  $('smodes').innerHTML = [['lib', '플랍 라이브러리'], ['agg', '보드별 비교'], ['live', '턴·리버 직접 풀기']].map(([k, v]) => `<button data-m="${k}" aria-pressed="${study.mode === k}">${v}</button>`).join('');
  $('livebox').hidden = study.mode !== 'live';
  $('aggbox').hidden = study.mode !== 'agg';
  if (study.mode === 'agg') { $('sresult').hidden = true; return showAgg(); }
  if (study.mode === 'live') renderLiveBox();
  const list = curList();
  $('sresult').hidden = !list.length;
  if (!list.length) return;
  study.s = Math.min(study.s, list.length - 1);
  const spot = list[study.s];
  study.n = Math.min(study.n, spot.nodes.length - 1);
  const node = spot.nodes[study.n];
  const board = boardCards(spot.board);
  $('boards').innerHTML = list.map((sp, i) => `<button data-s="${i}" aria-pressed="${i === study.s}" title="${esc(sp.desc)}">${boardCards(sp.board).map(miniCard).join('')}</button>`).join('');
  $('lines').innerHTML = spot.nodes.map((n, i) => `<button data-n="${i}" aria-pressed="${i === study.n}">${esc(lineName(spot, n))}</button>`).join('');
  $('views').innerHTML = [['strategy', '전략'], ['ev', 'EV']].map(([k, v]) => `<button data-v="${k}" aria-pressed="${study.view === k}">${v}</button>`).join('');
  const hcOf = {};
  node.hands.forEach(h => hcOf[h[0]] = handClass(handCards(h[0]), board));
  const filter = study.hc ? h => hcOf[h[0]] === study.hc : null;
  const agg = aggregate(node, board, filter);
  const hasEV = node.hands.length && node.hands[0][3].length;
  const cells = [];
  for (let i = 12; i >= 0; i--) for (let j = 12; j >= 0; j--) {
    const n = i === j ? RANKS[i] + RANKS[j] : i > j ? RANKS[i] + RANKS[j] + 's' : RANKS[j] + RANKS[i] + 'o';
    const g = agg[n];
    if (!g || g.w < 1e-3) { cells.push(`<button class="empty" data-c="${n}">${n.slice(0, 2)}</button>`); continue; }
    const probs = g.p.map(x => x / g.w), ev = g.ev / g.w;
    let bg;
    if (study.view === 'ev' && hasEV) bg = evColor(ev, node.pot);
    else {
      let acc = 0;
      bg = `linear-gradient(to top,${node.actions.map((a, k) => { const from = acc; acc += probs[k] * 100; return `${ACOLOR(a)} ${from}% ${acc}%`; }).join(',')})`;
    }
    const title = `${n} · ${node.actions.map((a, k) => `${shortA(a)} ${pct(probs[k])}`).join(', ')}${hasEV ? ` · EV ${ev.toFixed(2)}BB` : ''}`;
    cells.push(`<button data-c="${n}" class="${n === study.cls ? 'sel' : ''}" style="background:${bg}" title="${esc(title)}">${n.slice(0, 2)}${study.view === 'ev' && hasEV ? `<small>${ev.toFixed(1)}</small>` : ''}</button>`);
  }
  $('matrix').innerHTML = cells.join('');
  $('mlegend').innerHTML = (study.view === 'ev'
    ? `<span><i style="background:${evColor(0, 1)}"></i>EV 0</span><span><i style="background:${evColor(0.5, 1)}"></i>팟 절반</span><span><i style="background:${evColor(1, 1)}"></i>팟 이상</span><span>칸 숫자 = 그 핸드의 EV (BB)</span>`
    : node.actions.map(a => `<span><i style="background:${ACOLOR(a)}"></i>${esc(showA(a))}</span>`).join(''))
    + `<span>빈 칸 = ${study.hc ? '이 분류에 없는 핸드' : '이 상황에서 들고 있지 않은 핸드'} · 위쪽 삼각형 수딧, 아래쪽 오프수딧</span>`;

  const who = whoOf(spot, node);
  const totW = node.hands.reduce((s, h) => s + h[1], 0);
  const rangeEV = hasEV ? node.hands.reduce((s, h) => s + evTotal(h) * h[1], 0) / totW : 0;
  // 핸드 분류별
  const byHc = HCLASSES.map(c => {
    const hs = node.hands.filter(h => hcOf[h[0]] === c);
    const w = hs.reduce((s, h) => s + h[1], 0);
    const p = node.actions.map((_, k) => w ? hs.reduce((s, h) => s + h[2][k] * h[1], 0) / w : 0);
    const ev = w && hasEV ? hs.reduce((s, h) => s + evTotal(h) * h[1], 0) / w : 0;
    return { c, w: w / totW, p, ev };
  }).filter(x => x.w > 0.001);
  let html = `<h2>${esc(who)} 차례 · 팟 ${node.pot.toFixed(1)}BB</h2>
    <p class="note">${esc(spot.name)} · ${esc(spot.desc)} · ${esc(LINE(spot, node))}</p>
    <h3>레인지 전체 전략${hasEV ? ` · 레인지 EV ${rangeEV.toFixed(2)}BB (팟의 ${pct(rangeEV / node.pot)})` : ''}</h3>${stackHtml(node.actions, node.summary)}
    ${rows(node.actions.map((a, i) => [showA(a), node.summary[i]]))}
    <h3>핸드 분류별 (누르면 표에서 그 핸드만)</h3>
    <div class="hcs">${byHc.map(x => `<button data-h="${esc(x.c)}" aria-pressed="${study.hc === x.c}"><span>${esc(x.c)}</span><span class="note">${pct(x.w)}</span>${stackHtml(node.actions, x.p)}<span class="note">${hasEV ? x.ev.toFixed(1) + 'BB' : ''}</span></button>`).join('')}</div>`;
  if (study.cls && agg[study.cls]) {
    const g = agg[study.cls];
    const opp = node.opp.map(([hh, w]) => { const c = handCards(hh); return [c[0], c[1], w]; });
    html += `<h3>${esc(study.cls)} 무늬별 (승률은 상대 레인지 기준)</h3><div class="combos">${g.hands.map(h => {
      const hc = handCards(h[0]);
      const eq = equityVsRange(hc, board, opp, 1200);
      return `<div class="combo"><span>${hc.map(miniCard).join('')}</span>${stackHtml(node.actions, h[2])}<b>${pct(eq)}</b>
        ${hasEV ? `<div class="evs">${node.actions.map((a, k) => `<span${h[2][k] >= 0.2 ? ' class="on"' : ''}>${esc(shortA(a))} ${h[3][k].toFixed(2)}</span>`).join('')}</div>` : ''}</div>`;
    }).join('')}</div>
    <p class="note">막대 색은 표 아래 범례와 같아. 오른쪽 숫자는 승률, 아래 숫자는 액션별 EV(BB)야. 굵은 글씨가 솔버가 20% 이상 쓰는 액션.</p>`;
  } else html += `<p class="note">표에서 핸드를 누르면 무늬별 전략, 액션별 EV, 승률이 나와.</p>`;
  html += `<p class="note">이 보드 솔버 오차: 팟의 ${spot.expl}%</p>`;
  if (spot.live) html += `<div class="actions" style="justify-content:flex-start"><button class="act" id="practice-live">이 스팟으로 연습하기</button></div>`;
  $('sinfo').innerHTML = html;
}
$('boards').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.s = +b.dataset.s; study.cls = null; showStudy(); } });
$('smodes').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.mode = b.dataset.m; study.s = 0; study.n = 0; study.cls = null; study.hc = ''; showStudy(); } });
$('lines').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.n = +b.dataset.n; showStudy(); } });
$('views').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.view = b.dataset.v; showStudy(); } });
$('matrix').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { study.cls = b.dataset.c; showStudy(); } });
$('sinfo').addEventListener('click', e => {
  if (e.target.closest('#practice-live')) { drill.board = curList()[study.s].key; drill.line = ''; drill.cls = ''; drill.exact = null; location.hash = '#flop'; return; }
  const b = e.target.closest('button[data-h]'); if (b) { study.hc = study.hc === b.dataset.h ? '' : b.dataset.h; showStudy(); } });



/** EV를 "지금 이 자리에서 폴드 = 0" 기준으로: 이번 스트리트에 이미 낸 칩을 더해준다 */
function normEV(spot) {
  for (const n of spot.nodes) {
    const bet = [0, 0]; let p = 0;
    for (const a of n.path) {
      if (/^(베팅|레이즈|올인)/.test(a)) bet[p] = amountOf(a); else if (a === '콜') bet[p] = bet[1 - p];
      p = 1 - p;
    }
    const inv = bet[n.player === 'OOP' ? 0 : 1];
    if (inv) n.hands.forEach(h => { h[3] = h[3].map(x => +(x + inv).toFixed(2)); });
  }
  return spot;
}

// ------------------------------------------------------------ 턴·리버 직접 풀기 (브라우저 안 솔버)
const live = { from: '', line: 0, card: -1, size: 'fast', busy: false, prog: '', err: '' };
let worker = null, liveSeq = 0;
const amountOf = a => parseFloat((a.match(/[\d.]+/) || [0])[0]);
/** 라인이 끝난 뒤 팟과 남은 스택 */
function afterLine(pot0, stack0, path) {
  const bet = [0, 0]; let p = 0;
  for (const a of path) {
    if (/^(베팅|레이즈|올인)/.test(a)) bet[p] = amountOf(a);
    else if (a === '콜') bet[p] = bet[1 - p];
    p = 1 - p;
  }
  const b = Math.max(...bet);
  return { pot: +(pot0 + 2 * b).toFixed(3), stack: +(stack0 - b).toFixed(3) };
}
/** 다음 카드로 넘어가는 라인들 (체크-체크, 콜로 끝남) + 그때 두 사람 레인지 */
function lineEnds(spot) {
  const byPath = new Map(spot.nodes.map(n => [n.path.join('|'), n]));
  const out = [];
  for (const n of spot.nodes) {
    n.actions.forEach((a, ai) => {
      const closes = a === '콜' || (a === '체크' && n.path.length >= 1 && n.path[n.path.length - 1] === '체크');
      if (!closes) return;
      const P = [...n.path, a];
      if (P.some(x => x.startsWith('올인'))) return;
      const rng = [null, null];
      for (let k = P.length - 1; k >= 0; k--) {
        const nd = byPath.get(P.slice(0, k).join('|')); if (!nd) continue;
        const pl = nd.player === 'OOP' ? 0 : 1;
        if (rng[pl]) continue;
        const i = nd.actions.indexOf(P[k]);
        rng[pl] = nd.hands.map(h => [h[0], +(h[1] * h[2][i]).toFixed(5)]).filter(x => x[1] > 1e-4);
      }
      if (!rng[0] || !rng[1] || !rng[0].length || !rng[1].length) return;
      const { pot, stack } = afterLine(spot.pot, spot.stack, P);
      if (stack <= 0.05) return;
      const share = rng[0].reduce((s, x) => s + x[1], 0) / spot.nodes[0].hands.reduce((s, h) => s + h[1], 0);
      out.push({ path: P, label: LINE(spot, { path: P }), oop: rng[0], ip: rng[1], pot, stack, share });
    });
  }
  return out.sort((a, b) => b.share - a.share);
}
const fromList = () => [...SPOTS.map((sp, i) => ['L' + i, sp]), ...LIVE.map((sp, i) => ['V' + i, sp]).filter(([, sp]) => boardCards(sp.board).length === 4)];
function fromSpot() { const f = fromList().find(([k]) => k === live.from) || fromList()[0]; live.from = f[0]; return f[1]; }

function renderLiveBox() {
  const sp = fromSpot();
  const ends = lineEnds(sp);
  live.line = Math.min(live.line, Math.max(0, ends.length - 1));
  const board = boardCards(sp.board), isTurn = board.length === 3;
  if (board.includes(live.card)) live.card = -1;
  const opt = (v, label, sel) => `<option value="${esc(v)}"${v === sel ? ' selected' : ''}>${esc(label)}</option>`;
  const grid = [];
  for (let s = 3; s >= 0; s--) for (let r = 12; r >= 0; r--) {
    const c = r * 4 + s, used = board.includes(c);
    grid.push(`<button data-card="${c}" class="pc${SUITS[s] === 'h' || SUITS[s] === 'd' ? ' red' : ''}${c === live.card ? ' sel' : ''}" ${used || live.busy ? 'disabled' : ''} aria-label="${cardText(c)}">${RANKS[r] === 'T' ? '10' : RANKS[r]}<small>${SYM[SUITS[s]]}</small></button>`);
  }
  const e = ends[live.line];
  $('livebox').innerHTML = `
    <div class="lrow"><label>출발 보드 <select id="lv-from" ${live.busy ? 'disabled' : ''}>${fromList().map(([k, x]) => opt(k, `${boardCards(x.board).map(cardText).join(' ')}${x.live ? ' (직접 푼 턴)' : ' · ' + x.desc}`, live.from)).join('')}</select></label>
    <label>${isTurn ? '플랍' : '턴'} 라인 <select id="lv-line" ${live.busy ? 'disabled' : ''}>${ends.map((x, i) => opt(String(i), `${x.label} (팟 ${x.pot.toFixed(1)}BB)`, String(live.line))).join('')}</select></label></div>
    ${ends.length ? '' : '<p class="note">이 보드에서는 다음 카드로 넘어가는 라인이 없어.</p>'}
    <h3>${isTurn ? '턴' : '리버'} 카드 고르기</h3>
    <div class="picker">${grid.join('')}</div>
    <div class="lrow">${isTurn ? `<label>베팅 크기 <select id="lv-size" ${live.busy ? 'disabled' : ''}>${opt('fast', '빠르게: 75% 한 가지 (30초 정도)', live.size)}${opt('full', '자세히: 50%, 100% 두 가지 (2분 정도)', live.size)}</select></label>` : '<span class="note">리버는 33%, 75%, 125% 세 가지 크기로 풀어 (1초 정도)</span>'}
    <button class="act" id="lv-go" ${live.busy || live.card < 0 || !e ? 'disabled' : ''}>${live.card < 0 ? '카드를 먼저 골라줘' : `${cardText(live.card)} ${isTurn ? '턴' : '리버'} 풀기`}</button>
    ${live.busy ? '<button id="lv-stop">그만</button>' : ''}</div>
    <div class="note" id="lv-prog">${esc(live.err || live.prog)}</div>`;
}

function startSolve() {
  const sp = fromSpot(), e = lineEnds(sp)[live.line];
  if (!e || live.card < 0) return;
  const board = sp.board + RANKS[live.card >> 2] + SUITS[live.card & 3];
  const isTurn = boardCards(sp.board).length === 3;
  const s1 = { bet: [0.75], raise: [0.6] }, s2 = { bet: [0.5, 1.0], raise: [0.6] }, sR = { bet: [0.33, 0.75, 1.25], raise: [0.6] };
  const sizes = isTurn ? (live.size === 'full' ? [s1, s2, s2] : [s1, s1, s1]) : [s1, s1, sR];
  const cfg = {
    board, oop: e.oop, ip: e.ip, pot: e.pot, stack: e.stack, sizes, max_raises: 2,
    max_iterations: isTurn ? (live.size === 'full' ? 300 : 400) : 2000, target_exploitability: isTurn ? (live.size === 'full' ? 0.3 : 0.25) : 0.1, check_every: isTurn ? 25 : 50, dump_depth: isTurn ? 4 : 3,
  };
  if (!worker) worker = new Worker('solver-worker.js');
  const t0 = Date.now();
  live.busy = true; live.err = ''; live.prog = '솔버 준비 중...'; renderLiveBox();
  const meta = { name: sp.name, oop: sp.oop, ip: sp.ip, stack: e.stack, desc: `${sp.live ? sp.desc + ' → ' : `${sp.desc} · `}${e.label} → ${isTurn ? '턴' : '리버'} ${cardText(live.card)}`, ranges: [e.oop, e.ip] };
  worker.onmessage = ev => {
    const m = ev.data, sec = ((Date.now() - t0) / 1000).toFixed(0);
    if (m.type === 'progress') {
      live.prog = `${m.i}회 반복${m.e >= 0 ? ` · 오차 팟의 ${m.e.toFixed(2)}%` : ''} · ${sec}초`;
      const el = $('lv-prog'); if (el) el.textContent = live.prog;
      return;
    }
    live.busy = false;
    if (m.type === 'error') { live.err = '못 풀었어: ' + m.error; renderLiveBox(); return; }
    const spot = dumpToSpot(m.out, meta);
    LIVE.unshift(spot); if (LIVE.length > 12) LIVE.pop();
    live.prog = `다 풀었어: ${m.out.iterations}회 반복, 오차 팟의 ${m.out.exploitability_pct_pot.toFixed(2)}%, ${sec}초`;
    live.card = -1;
    study.s = 0; study.n = 0; study.cls = null; study.hc = '';
    if (!isTurn) { /* 리버면 출발점은 그대로 */ } else live.from = 'V0';
    showStudy();
  };
  worker.onerror = err => { live.busy = false; live.err = '솔버를 못 불러왔어: ' + (err.message || '알 수 없는 오류'); worker = null; renderLiveBox(); };
  worker.postMessage(cfg);
}

/** 솔버 결과(트리 덤프) → 스터디 화면용 스팟 */
function dumpToSpot(out, meta) {
  const init = meta.ranges.map(r => Object.fromEntries(r));
  const tot = init.map(m => Object.values(m).reduce((a, b) => a + b, 0));
  const nodes = [];
  const walk = (node, reach) => {
    const p = node.player === 'OOP' ? 0 : 1;
    const share = Object.values(reach[0]).reduce((a, b) => a + b, 0) / tot[0] * Object.values(reach[1]).reduce((a, b) => a + b, 0) / tot[1];
    if (share >= 0.01) nodes.push({
      path: node.path, player: node.player, pot: node.pot, actions: node.actions, summary: node.summary,
      hands: node.hands.map(h => [h.hand, h.weight, h.strategy, h.ev]),
      opp: Object.entries(reach[1 - p]).filter(x => x[1] > 1e-4), reach: share,
    });
    for (const ch of node.children) {
      const ai = node.actions.indexOf(ch.path[ch.path.length - 1]);
      const nr = [reach[0], reach[1]];
      nr[p] = Object.fromEntries(node.hands.map(h => [h.hand, h.weight * h.strategy[ai]]));
      walk(ch, nr);
    }
  };
  walk(out.tree, init);
  return normEV({ key: 'v' + (++liveSeq), board: out.board, desc: meta.desc, name: meta.name, oop: meta.oop, ip: meta.ip, pot: out.tree.pot, stack: meta.stack, expl: +out.exploitability_pct_pot.toFixed(2), nodes, live: true });
}

$('livebox').addEventListener('change', e => {
  if (e.target.id === 'lv-from') { live.from = e.target.value; live.line = 0; live.card = -1; }
  if (e.target.id === 'lv-line') live.line = +e.target.value;
  if (e.target.id === 'lv-size') live.size = e.target.value;
  renderLiveBox();
});
$('livebox').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || b.disabled) return;
  if (b.dataset.card != null) { live.card = +b.dataset.card; renderLiveBox(); }
  else if (b.id === 'lv-go') startSolve();
  else if (b.id === 'lv-stop') { worker && worker.terminate(); worker = null; live.busy = false; live.prog = '멈췄어.'; renderLiveBox(); }
});


// ------------------------------------------------------------ 보드별 비교 (라이브러리 전체)
const agg = { line: '', sort: 'board', dir: 1 };
function showAgg() {
  const lines = [];
  SPOTS.forEach(sp => sp.nodes.forEach(n => { const l = lineName(sp, n); if (!lines.includes(l)) lines.push(l); }));
  if (!lines.includes(agg.line)) agg.line = lines[0];
  const rowsData = SPOTS.map((sp, si) => {
    const ni = sp.nodes.findIndex(n => lineName(sp, n) === agg.line);
    if (ni < 0) return null;
    const n = sp.nodes[ni];
    const tw = n.hands.reduce((s, h) => s + h[1], 0);
    const ev = n.hands[0] && n.hands[0][3].length ? n.hands.reduce((s, h) => s + evTotal(h) * h[1], 0) / tw : NaN;
    return { sp, si, ni, n, ev, evp: ev / n.pot };
  }).filter(Boolean);
  // 액션 이름은 보드마다 같지만 (같은 트리), 혹시 다르면 그 보드 것을 쓴다
  const acts = rowsData.length ? rowsData[0].n.actions : [];
  const freq = (r, k) => { const i = r.n.actions.indexOf(acts[k]); return i < 0 ? 0 : r.n.summary[i]; };
  const key = r => agg.sort === 'board' ? r.si : agg.sort === 'ev' ? r.evp : freq(r, +agg.sort);
  rowsData.sort((a, b) => (key(a) - key(b)) * agg.dir);
  const mean = f => rowsData.reduce((s, r) => s + f(r), 0) / (rowsData.length || 1);
  const head = (k, label) => `<th><button class="sort${agg.sort === k ? ' on' : ''}" data-sort="${k}">${label}${agg.sort === k ? (agg.dir > 0 ? ' ▲' : ' ▼') : ''}</button></th>`;
  const who = rowsData.length ? whoOf(rowsData[0].sp, rowsData[0].n) : '';
  $('aggbox').innerHTML = `
    <div class="lrow"><label>상황 <select id="agg-line">${lines.map(l => `<option${l === agg.line ? ' selected' : ''}>${esc(l)}</option>`).join('')}</select></label>
    <span class="note">${esc(who)}가 보드마다 어떻게 다르게 치는지 비교해. 제목을 누르면 정렬돼.</span></div>
    <div class="aggwrap"><table class="evt agg"><thead><tr>${head('board', '보드')}<th>전략</th>${acts.map((a, k) => head(String(k), esc(shortA(a)))).join('')}${head('ev', 'EV')}<th></th></tr></thead><tbody>
    ${rowsData.map(r => `<tr><td><span class="mb">${boardCards(r.sp.board).map(miniCard).join('')}</span><small class="note">${esc(r.sp.desc)}</small></td>
      <td class="bar-td">${stackHtml(acts, acts.map((_, k) => freq(r, k)))}</td>
      ${acts.map((_, k) => `<td>${pct(freq(r, k))}</td>`).join('')}
      <td>${isNaN(r.ev) ? '-' : `${r.ev.toFixed(2)}<small> (${pct(r.evp)})</small>`}</td>
      <td><button class="small" data-open="${r.si}:${r.ni}">보기</button></td></tr>`).join('')}
    <tr class="avg"><td><b>평균</b></td><td class="bar-td">${stackHtml(acts, acts.map((_, k) => mean(r => freq(r, k))))}</td>${acts.map((_, k) => `<td><b>${pct(mean(r => freq(r, k)))}</b></td>`).join('')}<td><b>${mean(r => r.ev).toFixed(2)}</b></td><td></td></tr>
    </tbody></table></div>
    <p class="note">EV는 그 상황에서 ${esc(who)} 레인지 전체의 평균 기대값(BB)이고, 괄호는 팟 대비 비율이야. 이 상황에 가지 않는 보드는 빠져 있어.</p>`;
}
$('aggbox').addEventListener('change', e => { if (e.target.id === 'agg-line') { agg.line = e.target.value; showAgg(); } });
$('aggbox').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return;
  if (b.dataset.sort) { if (agg.sort === b.dataset.sort) agg.dir = -agg.dir; else { agg.sort = b.dataset.sort; agg.dir = b.dataset.sort === 'board' ? 1 : -1; } showAgg(); }
  if (b.dataset.open) { const [si, ni] = b.dataset.open.split(':').map(Number); study.mode = 'lib'; study.s = si; study.n = ni; study.cls = null; study.hc = ''; showStudy(); scrollTo(0, 0); }
});

// ------------------------------------------------------------ 분석
function groupBy(arr, f) { const m = new Map(); for (const x of arr) { const k = f(x); if (!m.has(k)) m.set(k, []); m.get(k).push(x); } return m; }
const avg = (arr, f) => arr.reduce((s, x) => s + f(x), 0) / (arr.length || 1);
let clearArmed = false;

function showAnalyze() {
  const F = store.recs.filter(r => r.m === 'f'), P = store.recs.filter(r => r.m === 'p');
  const el = $('analyze');
  if (!F.length && !P.length) {
    el.innerHTML = `<div class="panel"><h2>아직 기록이 없어</h2><p>플랍 연습이나 프리플랍 연습을 풀면 여기에 GTO 점수, EV 손실, 약점이 정리돼.</p>
      <div class="actions" style="justify-content:flex-start"><a class="btn act" href="#flop">플랍 연습 하러 가기</a><a class="btn" href="#preflop">프리포스트플랍 연습</a></div></div>`;
    return;
  }
  let html = '';
  if (F.length) {
    const score = Math.round(avg(F, r => r.s));
    const loss = F.reduce((s, r) => s + r.l, 0);
    const recent = F.slice(-20), recentScore = Math.round(avg(recent, r => r.s));
    const dist = GRADES.map(g => [g, F.filter(r => r.g === g.k).length]);
    html += `<div class="kpis">
      <div class="kpi"><b>${score}</b><span>GTO 점수 (포스트플랍 ${F.length}문제)</span></div>
      <div class="kpi"><b>${recentScore}</b><span>최근 ${recent.length}문제 점수</span></div>
      <div class="kpi"><b>${(loss / F.length).toFixed(2)}</b><span>결정당 평균 EV 손실 (BB)</span></div>
      <div class="kpi"><b>${loss.toFixed(1)}</b><span>총 EV 손실 (BB)</span></div>
    </div>
    <div class="panel"><h2>판정 분포</h2>
      <div class="bar">${dist.map(([g, n]) => n ? `<span style="width:${n / F.length * 100}%;background:${g.color}" title="${g.name} ${n}">${n / F.length > 0.08 ? g.name + ' ' + n : ''}</span>` : '').join('')}</div>
      <div class="legend">${dist.map(([g, n]) => `<span><i style="background:${g.color}"></i>${g.name} ${n}</span>`).join('')}</div>
    </div>`;

    // 약점: 상황 × 핸드 분류
    const weak = [...groupBy(F, r => r.ln + '\u0000' + r.c)].map(([k, rs]) => {
      const [ln, c] = k.split('\u0000');
      return { ln, c, n: rs.length, l: avg(rs, r => r.l), s: avg(rs, r => r.s) };
    }).filter(x => x.n >= 2 && x.l > 0.01).sort((a, b) => b.l * Math.sqrt(b.n) - a.l * Math.sqrt(a.n)).slice(0, 6);
    html += `<div class="panel"><h2>약점 (상황 × 핸드)</h2>${weak.length ? `<table class="evt"><thead><tr><th>상황</th><th>핸드</th><th>문제</th><th>평균 손실</th><th>점수</th><th></th></tr></thead><tbody>${weak.map(w => `<tr><td>${esc(w.ln)}</td><td>${esc(w.c)}</td><td>${w.n}</td><td>${w.l.toFixed(2)}BB</td><td>${Math.round(w.s)}</td><td><button class="small" data-drill-line="${esc(w.ln)}" data-drill-cls="${esc(w.c)}">연습</button></td></tr>`).join('')}</tbody></table>` : '<p class="note">같은 상황·핸드 종류로 2문제 이상 틀린 곳이 아직 없어. 더 풀면 보여줄게.</p>'}</div>`;

    // 상황별 빈도 비교
    const lines = [...groupBy(F, r => r.ln)].sort((a, b) => b[1].length - a[1].length);
    html += `<div class="panel"><h2>상황별 빈도: 나 vs GTO</h2><p class="note">같은 핸드들을 받았을 때 내가 고른 비율과 솔버 비율이야. 막대 차이가 크면 그 액션을 너무 많이(적게) 쓰는 거야.</p>${lines.map(([ln, rs]) => {
      const A = rs[0].A;
      const same = rs.filter(r => r.A.join() === A.join());
      const mine = A.map((_, k) => same.filter(r => r.ai === k).length / same.length);
      const gto = A.map((_, k) => avg(same, r => r.f[k]));
      const diff = A.map((a, k) => [a, mine[k] - gto[k]]).sort((x, y) => Math.abs(y[1]) - Math.abs(x[1]))[0];
      return `<div class="freq"><div class="fhead"><b>${esc(ln)}</b><span class="note">${rs.length}문제 · 점수 ${Math.round(avg(rs, r => r.s))} · 평균 손실 ${avg(rs, r => r.l).toFixed(2)}BB</span><button class="small" data-drill-line="${esc(ln)}" data-drill-cls="">연습</button></div>
        <div class="fr"><span>나</span>${stackHtml(A, mine)}</div><div class="fr"><span>GTO</span>${stackHtml(A, gto)}</div>
        <div class="legend">${A.map((a, k) => `<span><i style="background:${ACOLOR(a)}"></i>${esc(a)} ${pct(mine[k])} / ${pct(gto[k])}</span>`).join('')}</div>
        ${Math.abs(diff[1]) >= 0.15 && same.length >= 4 ? `<p class="note">‘${esc(diff[0])}’ 비율이 GTO보다 ${Math.round(Math.abs(diff[1]) * 100)}%p ${diff[1] > 0 ? '높아' : '낮아'}.</p>` : ''}</div>`;
    }).join('')}</div>`;

    // 핸드 분류별
    const byC = HCLASSES.map(c => [c, F.filter(r => r.c === c)]).filter(x => x[1].length);
    html += `<div class="panel"><h2>핸드 종류별</h2><table class="evt"><thead><tr><th>핸드</th><th>문제</th><th>점수</th><th>평균 손실</th></tr></thead><tbody>${byC.map(([c, rs]) => `<tr><td>${esc(c)}</td><td>${rs.length}</td><td>${Math.round(avg(rs, r => r.s))}</td><td>${avg(rs, r => r.l).toFixed(2)}BB</td></tr>`).join('')}</tbody></table></div>`;

    // 큰 실수 다시 풀기
    const worst = F.filter(r => r.l > 0).sort((a, b) => b.l - a.l).slice(0, 8);
    if (worst.length) html += `<div class="panel"><h2>가장 큰 실수</h2><div class="mistakes">${worst.map((r, i) => `<div class="mk"><span>${boardCards(r.b).map(miniCard).join('')}</span><span>${handCards(r.h).map(miniCard).join('')}</span>
      <span class="note">${esc(r.ln)}<br>나: ${esc(r.A[r.ai])} · 솔버: ${esc(r.A[r.f.indexOf(Math.max(...r.f))])} · −${r.l.toFixed(2)}BB</span>
      <button class="small" data-retry="${i}">다시 풀기</button></div>`).join('')}</div></div>`;
    el._worst = worst;
  }
  if (P.length) {
    const byPos = [...groupBy(P, r => r.pos)];
    html += `<div class="panel"><h2>프리플랍 (차트 정답률)</h2><table class="evt"><thead><tr><th>자리</th><th>문제</th><th>정답률</th></tr></thead><tbody>${byPos.map(([p, rs]) => `<tr><td>${esc(POS_KO[p] || p)}</td><td>${rs.length}</td><td>${pct(rs.filter(r => r.ok).length / rs.length)}</td></tr>`).join('')}</tbody></table>
    ${(() => { const wrong = P.filter(r => !r.ok).slice(-8).reverse(); return wrong.length ? `<p class="note">최근 틀린 핸드: ${wrong.map(r => `${esc(r.h)} (${esc(POS_KO[r.pos] || r.pos)}, 정답 ${esc(r.ans)})`).join(' · ')}</p>` : ''; })()}</div>`;
  }
  html += `<p class="note">기록은 ${store.db ? '네 계정에 저장돼서 다른 기기에서도 이어져' : '이 브라우저에 저장돼'}. <button class="small" id="clear">${clearArmed ? '정말 지울까? 한 번 더 누르면 지워져' : '기록 지우기'}</button></p>`;
  el.innerHTML = html;
}
$('analyze').addEventListener('click', async e => {
  const b = e.target.closest('button'); if (!b) return;
  if (b.id === 'clear') {
    if (!clearArmed) { clearArmed = true; return showAnalyze(); }
    clearArmed = false; await store.clear(); return showAnalyze();
  }
  if (b.dataset.retry != null) {
    const r = $('analyze')._worst[+b.dataset.retry];
    drill.board = ''; drill.line = ''; drill.cls = ''; drill.exact = { board: r.b, path: r.p, hand: r.h };
    location.hash = '#flop';
    return;
  }
  if (b.dataset.drillLine != null) {
    drill.board = ''; drill.line = b.dataset.drillLine; drill.cls = b.dataset.drillCls; drill.exact = null;
    location.hash = '#flop';
  }
});

// ------------------------------------------------------------ 라우팅
let cur = null;
const MODES = ['study', 'preflop', 'flop', 'analyze'];
function route() {
  const h = location.hash.slice(1);
  const mode = MODES.includes(h) ? h : 'study';
  $('study').hidden = mode !== 'study';
  $('analyze').hidden = mode !== 'analyze';
  $('practice').hidden = mode !== 'preflop' && mode !== 'flop';
  for (const m of MODES) {
    if (m === mode) $('nav-' + m).setAttribute('aria-current', 'page'); else $('nav-' + m).removeAttribute('aria-current');
  }
  document.querySelector('.toggle').style.display = mode === 'flop' ? '' : 'none';
  if (mode === 'study') return showStudy();
  if (mode === 'analyze') return showAnalyze();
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
    SPOTS = spots.map(normEV);
    route();
  })
  .catch(err => { $('table').innerHTML = `<div class="line">데이터를 못 불러왔어: ${esc(err.message)}</div>`; });
store.init();
}
