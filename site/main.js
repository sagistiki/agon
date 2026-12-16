// Agon interactive game shelf, multi-layer parallax, CRT/Flash switchers,
// clipboard copy, lightbox, and live GitHub Releases integration.
(() => {
  const REPO = 'sagistiki/agon';
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // ---- 14 Games Data (razor-short, punchy descriptions) ----
  const GAMES = [
    {
      id: 'chess', name: 'Chess', shortTag: '2D · 3D',
      tags: ['FIDE Rules', '2D + 3D Walnut', 'Move Reasons'],
      line: 'Maple & walnut set with full rules, promotions, draw offers, and live move reasoning.',
      views: [
        { label: '3D Board', src: 'assets/img/chess-3d.jpg' },
        { label: 'Live UI', src: 'assets/img/chess-ui.jpg' },
      ],
    },
    {
      id: 'go', name: 'Go', shortTag: '9·13·19',
      tags: ['Chinese Rules', 'Auto Dead-Stones', 'SGF + JSON'],
      line: 'Kaya wood 9×9, 13×13, and 19×19 with automatic dead-stone playout proposals.',
      views: [
        { label: '3D Kaya', src: 'assets/img/go-3d.jpg' },
        { label: 'Live UI', src: 'assets/img/go-ui.jpg' },
      ],
    },
    {
      id: 'poker', name: 'Poker', shortTag: '2–6 Seats',
      tags: ['No-Limit Hold’em', 'Up to 5 AIs', 'Art Nouveau Deck'],
      line: 'Seat up to 5 models around one table—private hole cards, side pots, and custom vintage cards.',
      views: [
        { label: '3D Felt', src: 'assets/img/poker-3d.jpg' },
        { label: '6-Seat Ring', src: 'assets/img/poker-six.jpg' },
      ],
    },
    {
      id: 'backgammon', name: 'Backgammon', shortTag: 'Dice · 3D',
      tags: ['Unbiased Dice', '3D Wood', 'Tymbal Audio'],
      line: 'Inlaid wood board with seeded xoshiro256** dice rolls and smooth stone motion.',
      views: [{ label: '3D Wood', src: 'assets/img/backgammon-3d.jpg' }],
    },
    {
      id: 'sea_battle', name: 'Sea Battle', shortTag: 'Hidden Fleet',
      tags: ['5 or 10 Ships', 'Simultaneous Setup', '3D Case'],
      line: 'Twin wooden naval cases with private fleet placement that the model never gets to peek at.',
      views: [
        { label: '3D Case', src: 'assets/img/sea-battle-3d.jpg' },
        { label: 'Radar UI', src: 'assets/img/sea-ui.jpg' },
      ],
    },
    {
      id: 'durak', name: 'Durak', shortTag: '2–4 Seats',
      tags: ['36-Card Deck', 'Throw-In & Pass', 'Multi-Model'],
      line: 'Classic 2–4 player Durak—every connected AI gets its own MCP session and private hand.',
      views: [
        { label: '3D Table', src: 'assets/img/durak-3d.jpg' },
        { label: '4-Seat UI', src: 'assets/img/durak-four.jpg' },
      ],
    },
    {
      id: 'visual_novel', name: 'Visual Novel', shortTag: 'EN · עברית',
      tags: ['8 Worlds', 'Grounded Horror', 'Hebrew RTL'],
      line: 'Co-write branching stories on a glowing CRT with colored ASCII art, Tymbal voice & Story Compass.',
      views: [
        { label: 'English CRT', src: 'assets/img/novel-en.jpg' },
        { label: 'עברית RTL', src: 'assets/img/novel-he.jpg' },
      ],
    },
    {
      id: 'flash', name: 'Flash Mode', shortTag: 'Bring .swf',
      tags: ['Ruffle Metal', '0 Bundled ROMs', 'AI Pilot'],
      line: 'Drop your own .swf files onto Agon—play natively or let an AI control keyboard & mouse.',
      views: [{ label: 'Drop Deck', src: 'assets/img/flash-empty.jpg' }],
    },
    {
      id: 'hex', name: 'Hex', shortTag: 'Ceramic',
      tags: ['9·11·13', 'Swap Rule', 'Zero Draws'],
      line: 'Glazed ceramic tiles with the pie/swap rule—pure topological connection.',
      views: [{ label: '3D Ceramic', src: 'assets/img/hex-3d.jpg' }],
    },
    {
      id: 'checkers', name: 'Checkers', shortTag: '2D · 3D',
      tags: ['Flying Kings', 'English Rules', 'Multi-Jumps'],
      line: 'Warm walnut board with Israeli flying kings and English draughts.',
      views: [{ label: '3D Board', src: 'assets/img/checkers-3d.jpg' }],
    },
    {
      id: 'mancala', name: 'Mancala', shortTag: 'Kalah',
      tags: ['Carved Teak', 'Glass Stones', 'Counting'],
      line: 'Carved teak pits and translucent glass stones built to test exact counting chains.',
      views: [{ label: '3D Teak', src: 'assets/img/mancala-3d.jpg' }],
    },
    {
      id: 'dots_and_boxes', name: 'Dots & Boxes', shortTag: 'Pegboard',
      tags: ['Walnut & Brass', '3×3 to 7×7', 'Chain Tactics'],
      line: 'Walnut pegboard and brass pegs where sacrifices and double-cross chains win.',
      views: [{ label: '3D Pegboard', src: 'assets/img/dots-3d.jpg' }],
    },
    {
      id: 'four_in_a_row', name: 'Four in a Row', shortTag: 'Gravity 3D',
      tags: ['Standing Frame', 'Falling Discs', '2D + 3D'],
      line: 'Classic standing frame with smooth disc drops and sharp diagonal tactics.',
      views: [{ label: '3D Frame', src: 'assets/img/four-3d.jpg' }],
    },
    {
      id: 'bulls_and_cows', name: 'Bulls & Cows', shortTag: 'Deduction',
      tags: ['Paper Notebook', 'Private Code', '3–5 Digits'],
      line: 'Squared paper notebook with pen audio—your secret code stays strictly off the model’s eyes.',
      views: [{ label: 'Notebook UI', src: 'assets/img/bulls-ui.jpg?v=2' }],
    },
  ];

  // ---- Interactive Game Select Console ----
  const rackEl = document.getElementById('game-rack');
  const stageName = document.getElementById('stage-name');
  const stageTags = document.getElementById('stage-tags');
  const stageViews = document.getElementById('stage-views');
  const stageImg = document.getElementById('stage-img');
  const stageLine = document.getElementById('stage-line');
  const stageId = document.getElementById('stage-id');
  const counterEl = document.getElementById('game-counter');
  let activeIdx = 0;

  const setStageImage = (src, caption) => {
    stageImg.style.opacity = '0.35';
    const tmp = new Image();
    tmp.onload = () => {
      stageImg.src = src;
      stageImg.dataset.caption = caption;
      stageImg.style.opacity = '1';
    };
    tmp.src = src;
  };

  const selectGame = (idx) => {
    activeIdx = (idx + GAMES.length) % GAMES.length;
    const g = GAMES[activeIdx];

    stageName.textContent = g.name;
    stageLine.textContent = g.line;
    stageId.textContent = `game_open("${g.id}")`;
    counterEl.textContent = `${String(activeIdx + 1).padStart(2, '0')} / ${GAMES.length}`;

    stageTags.innerHTML = g.tags.map((t) => `<span>${t}</span>`).join('');
    stageViews.innerHTML = '';
    if (g.views.length > 1) {
      g.views.forEach((v, vi) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = `vbtn${vi === 0 ? ' active' : ''}`;
        b.textContent = v.label;
        b.addEventListener('click', () => {
          stageViews.querySelectorAll('.vbtn').forEach((x) => x.classList.toggle('active', x === b));
          setStageImage(v.src, `${g.name} (${v.label}) — ${g.line}`);
        });
        stageViews.appendChild(b);
      });
    }
    setStageImage(g.views[0].src, `${g.name} — ${g.line}`);

    [...rackEl.children].forEach((btn, bi) => {
      const on = bi === activeIdx;
      btn.classList.toggle('active', on);
      btn.setAttribute('aria-selected', String(on));
    });
  };

  if (rackEl) {
    GAMES.forEach((g, i) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'cartridge';
      btn.role = 'option';
      btn.innerHTML = `
        <img src="${g.views[0].src}" alt="" loading="lazy">
        <span><b class="cname">${g.name}</b><small class="ctag">${g.shortTag}</small></span>
      `;
      btn.addEventListener('click', () => selectGame(i));
      rackEl.appendChild(btn);
    });
    selectGame(0);

    document.getElementById('game-prev')?.addEventListener('click', () => selectGame(activeIdx - 1));
    document.getElementById('game-next')?.addEventListener('click', () => selectGame(activeIdx + 1));
    document.getElementById('stage-zoom')?.addEventListener('click', () => stageImg.click());
  }

  // ---- Arena strip switcher ----
  const arenaPreview = document.getElementById('arena-preview');
  const arenaCap = document.getElementById('arena-caption');
  document.querySelectorAll('[data-arena]').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('[data-arena]').forEach((b) => b.classList.toggle('active', b === btn));
      if (arenaPreview) {
        arenaPreview.src = btn.dataset.arena;
        arenaPreview.dataset.caption = btn.dataset.arenaCap;
      }
      if (arenaCap) arenaCap.textContent = btn.dataset.arenaCap;
    });
  });

  // ---- CRT Visual Novel EN / HE toggle ----
  const crtImg = document.getElementById('crt-img');
  document.querySelectorAll('[data-crt]').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('[data-crt]').forEach((b) => b.classList.toggle('active', b === btn));
      if (crtImg) {
        crtImg.src = btn.dataset.crt;
        crtImg.dataset.caption = btn.dataset.crtCap;
      }
    });
  });

  // ---- Animated Flash AI Keystroke HUD ----
  const flashCmd = document.getElementById('flash-hud-cmd');
  if (flashCmd && !still) {
    const cmds = [
      'game_move("Right 300") → next frame',
      'game_move("hover 410,280; click") → menu opened',
      'game_move("Left x3; Space") → combo landed',
      'game_move("settle") → waiting for animation',
      'game_move("note jump takes 220ms") → saved',
    ];
    let ci = 0;
    setInterval(() => {
      ci = (ci + 1) % cmds.length;
      flashCmd.textContent = cmds[ci];
    }, 2400);
  }

  // ---- Install Connect Tabs & Copy ----
  document.querySelectorAll('[data-ctab]').forEach((tab) => {
    tab.addEventListener('click', () => {
      const k = tab.dataset.ctab;
      document.querySelectorAll('[data-ctab]').forEach((t) => t.classList.toggle('active', t === tab));
      document.querySelectorAll('[data-cpane]').forEach((p) => p.classList.toggle('active', p.dataset.cpane === k));
    });
  });

  document.querySelectorAll('[data-copy]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const el = document.querySelector(btn.dataset.copy);
      if (!el) return;
      try {
        await navigator.clipboard.writeText(el.textContent.trim());
        btn.textContent = 'Copied';
      } catch {
        btn.textContent = 'Copy';
      }
      setTimeout(() => { btn.textContent = 'Copy'; }, 1600);
    });
  });

  // ---- Multi-layer Scroll & Pointer Parallax ----
  const bar = document.querySelector('.progress span');
  const layers = [...document.querySelectorAll('[data-parallax]')];
  let px = 0, py = 0, ticking = false;

  const update = () => {
    ticking = false;
    const y = window.scrollY;
    const max = document.documentElement.scrollHeight - window.innerHeight;
    if (bar) bar.style.setProperty('--p', max > 0 ? (y / max).toFixed(4) : 0);
    if (still) return;

    for (const el of layers) {
      const sp = parseFloat(el.dataset.parallax || '0');
      const r = el.getBoundingClientRect();
      const center = r.top + r.height / 2 - window.innerHeight / 2;
      const ty = center * sp;
      const depth = parseFloat(el.dataset.depth || '0');
      if (depth > 0) {
        el.style.transform = `translate3d(${(px * depth).toFixed(1)}px, ${(ty + py * depth).toFixed(1)}px, 0)`;
      } else {
        el.style.transform = `translate3d(0, ${ty.toFixed(1)}px, 0)`;
      }
    }
  };

  const req = () => { if (!ticking) { ticking = true; requestAnimationFrame(update); } };
  window.addEventListener('scroll', req, { passive: true });
  if (!still && window.matchMedia('(hover: hover)').matches) {
    window.addEventListener('pointermove', (e) => {
      px = (e.clientX / Math.max(window.innerWidth, 1) - 0.5) * 1.4;
      py = (e.clientY / Math.max(window.innerHeight, 1) - 0.5) * 1.4;
      req();
    }, { passive: true });
  }
  update();

  // ---- Lightbox ----
  const lb = document.getElementById('lightbox');
  const lbImg = document.getElementById('lb-img');
  const lbCap = document.getElementById('lb-cap');
  document.addEventListener('click', (e) => {
    const img = e.target.closest('.zoomable');
    if (img && lb) {
      lbImg.src = img.src;
      lbImg.alt = img.alt || '';
      lbCap.textContent = img.dataset.caption || img.alt || '';
      lb.hidden = false;
    } else if (e.target === lb || e.target.closest('.lb-close')) {
      lb.hidden = true;
    }
  });
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && lb) lb.hidden = true;
  });

  // ---- Live GitHub Release Version & Direct Download Link ----
  const fmtMb = (b) => `${(b / 1048576).toFixed(1)} MB`;
  const fmtDate = (iso) => new Date(iso).toLocaleDateString('en-US', { day: 'numeric', month: 'short', year: 'numeric' });

  fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: 'application/vnd.github+json' } })
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then((rel) => {
      const ver = (rel.tag_name || '').replace(/^v/, '');
      const asset = (rel.assets || []).find((a) => /agon-.*macos.*\.zip$/i.test(a.name))
        || (rel.assets || []).find((a) => /\.zip$/i.test(a.name));
      document.querySelectorAll('[data-release]').forEach((el) => {
        el.textContent = `v${ver} · macOS Metal · MCP`;
      });
      document.querySelectorAll('[data-release-date]').forEach((el) => {
        el.textContent = `Version ${ver} (${fmtDate(rel.published_at)}) · macOS 13+ Apple Silicon · MIT License.`;
      });
      if (asset) {
        document.querySelectorAll('[data-asset="macos"]').forEach((a) => { a.href = asset.browser_download_url; });
        document.querySelectorAll('[data-asset-meta="macos"]').forEach((m) => { m.textContent = `Apple Silicon · ${fmtMb(asset.size)}`; });
      }
    })
    .catch(() => {});

  fetch(`https://api.github.com/repos/${REPO}`)
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then((repo) => {
      const s = document.querySelector('[data-stars]');
      if (s && repo.stargazers_count > 0) { s.textContent = `★ ${repo.stargazers_count}`; s.hidden = false; }
    })
    .catch(() => {});
})();
