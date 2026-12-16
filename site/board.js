// 1) Subtle tabletop felt & wooden grid parallax background canvas
// 2) Playable Four-in-a-Row mini duel with AI reasoning & synthesized wooden knock audio
(() => {
  // ---- Background Tabletop Grid ----
  const canvas = document.querySelector('.table-bg');
  if (canvas) {
    const ctx = canvas.getContext('2d');
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    let w = 0, h = 0, dpr = Math.min(window.devicePixelRatio || 1, 2);
    let mx = 0.5, my = 0.5, smx = 0.5, smy = 0.5;

    const resize = () => {
      w = canvas.clientWidth || window.innerWidth;
      h = canvas.clientHeight || window.innerHeight;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    window.addEventListener('resize', resize, { passive: true });
    window.addEventListener('pointermove', (e) => {
      mx = e.clientX / Math.max(window.innerWidth, 1);
      my = e.clientY / Math.max(window.innerHeight, 1);
    }, { passive: true });
    resize();

    const draw = () => {
      smx += (mx - smx) * 0.05;
      smy += (my - smy) * 0.05;
      ctx.clearRect(0, 0, w, h);
      const cell = 64;
      const ox = (smx - 0.5) * -26;
      const oy = (smy - 0.5) * -18;
      const cols = Math.ceil(w / cell) + 2;
      const rows = Math.ceil(h / cell) + 2;

      ctx.strokeStyle = 'rgba(230, 193, 134, 0.05)';
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (let c = 0; c <= cols; c++) {
        const x = Math.round(c * cell + ox) + 0.5;
        ctx.moveTo(x, 0); ctx.lineTo(x, h);
      }
      for (let r = 0; r <= rows; r++) {
        const y = Math.round(r * cell + oy) + 0.5;
        ctx.moveTo(0, y); ctx.lineTo(w, y);
      }
      ctx.stroke();
      if (!reduced) requestAnimationFrame(draw);
    };
    requestAnimationFrame(draw);
  }

  // ---- Playable Mini Four-in-a-Row Duel ----
  const colsEl = document.getElementById('c4-cols');
  if (!colsEl) return;

  const COLS = 7, ROWS = 6;
  const seatYou = document.getElementById('seat-you');
  const seatAi = document.getElementById('seat-ai');
  const statusEl = document.getElementById('duel-status');
  const toolEl = document.getElementById('mcp-tool');
  const callEl = document.getElementById('mcp-call');
  const reasonEl = document.getElementById('mcp-reason');
  const resetBtn = document.getElementById('duel-reset');
  const soundBtn = document.getElementById('duel-sound');

  let board = [];
  let turn = 1; // 1 = human (gold), 2 = AI (crimson)
  let over = false;
  let thinking = false;
  let soundOn = true;
  let audioCtx = null;

  // Tiny synthesized wooden knock (inspired by Tymbal)
  const playKnock = (pitch = 220, dur = 0.065) => {
    if (!soundOn) return;
    try {
      audioCtx = audioCtx || new (window.AudioContext || window.webkitAudioContext)();
      if (audioCtx.state === 'suspended') audioCtx.resume();
      const osc = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(pitch, audioCtx.currentTime);
      osc.frequency.exponentialRampToValueAtTime(pitch * 0.42, audioCtx.currentTime + dur);
      gain.gain.setValueAtTime(0.16, audioCtx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, audioCtx.currentTime + dur);
      osc.connect(gain); gain.connect(audioCtx.destination);
      osc.start(); osc.stop(audioCtx.currentTime + dur);
    } catch {}
  };

  if (soundBtn) {
    soundBtn.addEventListener('click', () => {
      soundOn = !soundOn;
      soundBtn.textContent = soundOn ? '🔊' : '🔇';
    });
  }

  const checkWin = (b, p) => {
    const dirs = [[1,0],[0,1],[1,1],[1,-1]];
    for (let c = 0; c < COLS; c++) {
      for (let r = 0; r < ROWS; r++) {
        if (b[c][r] !== p) continue;
        for (const [dc, dr] of dirs) {
          const line = [[c, r]];
          for (let k = 1; k < 4; k++) {
            const nc = c + dc * k, nr = r + dr * k;
            if (nc >= 0 && nc < COLS && nr >= 0 && nr < ROWS && b[nc][nr] === p) {
              line.push([nc, nr]);
            }
          }
          if (line.length === 4) return line;
        }
      }
    }
    return null;
  };

  const dropRow = (b, c) => {
    for (let r = ROWS - 1; r >= 0; r--) if (b[c][r] === 0) return r;
    return -1;
  };

  const chooseAiMove = () => {
    const legal = [];
    for (let c = 0; c < COLS; c++) if (dropRow(board, c) !== -1) legal.push(c);
    if (!legal.length) return null;

    // 1. Immediate AI win
    for (const c of legal) {
      const r = dropRow(board, c);
      board[c][r] = 2;
      const win = checkWin(board, 2);
      board[c][r] = 0;
      if (win) return { col: c, reason: `Connecting four on column ${c + 1} to seal the game.` };
    }
    // 2. Block player's immediate win
    for (const c of legal) {
      const r = dropRow(board, c);
      board[c][r] = 1;
      const threat = checkWin(board, 1);
      board[c][r] = 0;
      if (threat) return { col: c, reason: `Blocking your 4-in-a-row threat on column ${c + 1}.` };
    }
    // 3. Heuristic: avoid giving player an immediate win above, prefer center & adjacency
    let best = legal[0], bestScore = -1e9, bestWhy = '';
    const order = [3, 2, 4, 1, 5, 0, 6];
    for (const c of order) {
      if (!legal.includes(c)) continue;
      const r = dropRow(board, c);
      let score = (4 - Math.abs(3 - c)) * 4;
      let why = c === 3 ? 'Claiming the center column for maximum diagonal reach.'
        : `Building pressure on column ${c + 1} toward the center.`;

      // Check if stacking gives human a winning slot right above
      board[c][r] = 2;
      if (r > 0) {
        board[c][r - 1] = 1;
        if (checkWin(board, 1)) {
          score -= 50;
          why = `Playing column ${c + 1} as the safest remaining lane.`;
        }
        board[c][r - 1] = 0;
      }
      // Bonus for adjacent friendly pieces
      for (const [dc, dr] of [[1,0],[-1,0],[0,1],[1,1],[-1,1],[1,-1],[-1,-1]]) {
        const nc = c + dc, nr = r + dr;
        if (nc >= 0 && nc < COLS && nr >= 0 && nr < ROWS && board[nc][nr] === 2) {
          score += 5;
          why = `Extending my red chain on column ${c + 1} to force a fork.`;
        }
      }
      board[c][r] = 0;
      score += Math.random() * 1.5;
      if (score > bestScore) { bestScore = score; best = c; bestWhy = why; }
    }
    return { col: best, reason: bestWhy };
  };

  const renderCells = (winCells = null) => {
    const winSet = new Set((winCells || []).map(([c, r]) => `${c},${r}`));
    for (let c = 0; c < COLS; c++) {
      const colBtn = colsEl.children[c];
      colBtn.disabled = over || thinking || dropRow(board, c) === -1;
      for (let r = 0; r < ROWS; r++) {
        const cell = colBtn.children[r];
        const val = board[c][r];
        const existing = cell.firstElementChild;
        if (val === 0) {
          if (existing) existing.remove();
        } else {
          if (!existing) {
            const disc = document.createElement('span');
            disc.className = `c4-disc p${val}`;
            cell.appendChild(disc);
          }
          cell.firstElementChild.classList.toggle('win', winSet.has(`${c},${r}`));
        }
      }
    }
  };

  const setSeats = (active) => {
    seatYou.classList.toggle('active', active === 'you');
    seatAi.classList.toggle('active', active === 'ai');
  };

  const playHuman = (c) => {
    if (over || thinking || turn !== 1) return;
    const r = dropRow(board, c);
    if (r === -1) return;

    board[c][r] = 1;
    playKnock(290, 0.06);
    const win = checkWin(board, 1);
    renderCells(win);

    if (win) {
      over = true;
      statusEl.textContent = 'You win! Click ↺ to play again';
      toolEl.textContent = 'game_record';
      callEl.textContent = `winner: "you" · saved to JSON`;
      reasonEl.innerHTML = 'Nice fork! In Agon, you can now run <b>game_analysis</b> to review the match.';
      setSeats('you');
      return;
    }

    if (board.every((col) => col[0] !== 0)) {
      over = true;
      statusEl.textContent = 'Draw! Click ↺ for a rematch';
      return;
    }

    turn = 2;
    thinking = true;
    setSeats('ai');
    statusEl.textContent = 'AI reading game_state…';
    toolEl.textContent = 'game_state';
    callEl.textContent = `you played col ${c + 1} · AI thinking…`;
    renderCells();

    setTimeout(() => {
      const pick = chooseAiMove();
      if (!pick) return;
      const ar = dropRow(board, pick.col);
      board[pick.col][ar] = 2;
      playKnock(185, 0.075);
      const aiWin = checkWin(board, 2);
      thinking = false;

      toolEl.textContent = 'game_move';
      callEl.textContent = `{ move: "${pick.col + 1}", reason: "${pick.reason}" }`;
      reasonEl.innerHTML = `<b>AI reason:</b> ${pick.reason}`;

      if (aiWin) {
        over = true;
        statusEl.textContent = 'AI wins! Click ↺ for a rematch';
        renderCells(aiWin);
        return;
      }
      if (board.every((col) => col[0] !== 0)) {
        over = true;
        statusEl.textContent = 'Draw! Click ↺ for a rematch';
        renderCells();
        return;
      }

      turn = 1;
      setSeats('you');
      statusEl.textContent = 'Your turn · pick a column';
      renderCells();
    }, 460);
  };

  const reset = () => {
    board = Array.from({ length: COLS }, () => Array(ROWS).fill(0));
    turn = 1; over = false; thinking = false;
    // Start with 1 friendly opening pair so the board immediately looks alive
    board[3][5] = 1;
    board[2][5] = 2;
    setSeats('you');
    statusEl.textContent = 'Your turn · drop a gold piece';
    toolEl.textContent = 'game_move';
    callEl.textContent = `{ move: "3", reason: "Contesting your center opening." }`;
    reasonEl.innerHTML = '<b>AI reason:</b> Contesting your center opening. Click any column to reply!';
    renderCells();
  };

  // Build 7 clickable columns
  colsEl.innerHTML = '';
  for (let c = 0; c < COLS; c++) {
    const colBtn = document.createElement('button');
    colBtn.type = 'button';
    colBtn.className = 'c4-col';
    colBtn.setAttribute('aria-label', `Drop disc in column ${c + 1}`);
    for (let r = 0; r < ROWS; r++) {
      const cell = document.createElement('span');
      cell.className = 'c4-cell';
      colBtn.appendChild(cell);
    }
    colBtn.addEventListener('click', () => playHuman(c));
    colsEl.appendChild(colBtn);
  }

  if (resetBtn) resetBtn.addEventListener('click', () => { playKnock(340, 0.05); reset(); });
  reset();
})();
