// Agon website motion: scroll parallax, pointer depth, reveal, filter tabs,
// preview switchers, lightbox, clipboard helpers, and live GitHub release links.
(() => {
  const REPO = 'sagistiki/agon';
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // ---- Reveal on scroll ----
  const reveal = document.querySelectorAll('[data-reveal]');
  if ('IntersectionObserver' in window && !still) {
    const io = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (e.isIntersecting) {
          e.target.classList.add('in');
          io.unobserve(e.target);
        }
      }
    }, { threshold: 0.1, rootMargin: '0px 0px -36px 0px' });
    reveal.forEach((el) => io.observe(el));
  } else {
    reveal.forEach((el) => el.classList.add('in'));
  }

  // ---- Counters ----
  const countUp = (el) => {
    const target = Number(el.dataset.count);
    if (!Number.isFinite(target) || still) {
      el.textContent = el.dataset.count;
      return;
    }
    const t0 = performance.now();
    const dur = 1100;
    const step = (now) => {
      const k = Math.min(1, (now - t0) / dur);
      el.textContent = String(Math.round(target * (1 - Math.pow(1 - k, 3))));
      if (k < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };
  const counters = document.querySelectorAll('[data-count]');
  if ('IntersectionObserver' in window && !still) {
    const co = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (e.isIntersecting) {
          countUp(e.target);
          co.unobserve(e.target);
        }
      }
    }, { threshold: 0.5 });
    counters.forEach((el) => co.observe(el));
  }

  // ---- Scroll progress, nav glass & multi-layer parallax ----
  const nav = document.querySelector('.nav');
  const bar = document.querySelector('.progress span');
  const layers = [...document.querySelectorAll('[data-parallax]')];
  const floatCards = [...document.querySelectorAll('.float-card')];
  let px = 0, py = 0, ticking = false;

  const updateParallax = () => {
    ticking = false;
    const y = window.scrollY;
    const max = document.documentElement.scrollHeight - window.innerHeight;
    if (nav) nav.classList.toggle('scrolled', y > 24);
    if (bar) bar.style.setProperty('--p', max > 0 ? (y / max).toFixed(4) : 0);
    if (still) return;

    for (const el of layers) {
      const speed = parseFloat(el.dataset.parallax || '0');
      const r = el.getBoundingClientRect();
      const centerOff = r.top + r.height / 2 - window.innerHeight / 2;
      const ty = centerOff * speed;
      const depth = parseFloat(el.dataset.depth || '0');
      if (depth > 0) {
        const baseRot = el.classList.contains('float-tl') ? -6
          : el.classList.contains('float-tr') ? 5
          : el.classList.contains('float-bl') ? 4 : -5;
        el.style.transform = `translate3d(${(px * depth).toFixed(1)}px, ${(ty + py * depth).toFixed(1)}px, 0) rotate(${baseRot}deg)`;
      } else {
        el.style.transform = `translate3d(0, ${ty.toFixed(1)}px, 0)`;
      }
    }
  };

  const requestUpdate = () => {
    if (!ticking) {
      ticking = true;
      requestAnimationFrame(updateParallax);
    }
  };

  window.addEventListener('scroll', requestUpdate, { passive: true });
  if (!still && floatCards.length && window.matchMedia('(hover: hover)').matches) {
    window.addEventListener('pointermove', (e) => {
      px = (e.clientX / Math.max(window.innerWidth, 1) - 0.5) * 1.4;
      py = (e.clientY / Math.max(window.innerHeight, 1) - 0.5) * 1.4;
      requestUpdate();
    }, { passive: true });
  }
  updateParallax();

  // ---- Card specular light + subtle 3D tilt ----
  if (!still && window.matchMedia('(hover: hover)').matches) {
    document.querySelectorAll('.card').forEach((card) => {
      card.addEventListener('pointermove', (e) => {
        const r = card.getBoundingClientRect();
        const x = (e.clientX - r.left) / r.width;
        const y = (e.clientY - r.top) / r.height;
        card.style.setProperty('--mx', `${(x * 100).toFixed(1)}%`);
        card.style.setProperty('--my', `${(y * 100).toFixed(1)}%`);
        card.style.setProperty('--rx', `${((0.5 - y) * 5).toFixed(2)}deg`);
        card.style.setProperty('--ry', `${((x - 0.5) * 6).toFixed(2)}deg`);
      });
      card.addEventListener('pointerleave', () => {
        card.style.setProperty('--rx', '0deg');
        card.style.setProperty('--ry', '0deg');
      });
    });
  }

  // ---- Seamless marquee duplication ----
  const track = document.querySelector('.track');
  if (track) {
    [...track.children].forEach((img) => {
      const copy = img.cloneNode(true);
      copy.setAttribute('aria-hidden', 'true');
      track.appendChild(copy);
    });
  }

  // ---- Game category filter ----
  const chips = document.querySelectorAll('[data-filter]');
  const cards = document.querySelectorAll('.game-grid .card');
  chips.forEach((chip) => {
    chip.addEventListener('click', () => {
      const cat = chip.dataset.filter;
      chips.forEach((c) => {
        const on = c === chip;
        c.classList.toggle('active', on);
        c.setAttribute('aria-selected', String(on));
      });
      cards.forEach((card) => {
        const show = cat === 'all' || card.dataset.cat === cat;
        card.classList.toggle('hidden', !show);
      });
    });
  });

  // ---- Interactive screenshot swap tabs ----
  document.querySelectorAll('[data-swap-target]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const targetId = btn.dataset.swapTarget;
      const img = document.getElementById(targetId);
      const cap = document.getElementById(`${targetId}-cap`);
      if (!img) return;
      img.src = btn.dataset.src;
      img.dataset.caption = btn.dataset.cap || '';
      if (cap) cap.textContent = btn.dataset.cap || '';
      btn.parentElement.querySelectorAll('.seg').forEach((b) => b.classList.toggle('active', b === btn));
    });
  });

  // ---- MCP setup tabs ----
  const codeTabs = document.querySelectorAll('[data-code-tab]');
  const codePanes = document.querySelectorAll('[data-pane]');
  codeTabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      const key = tab.dataset.codeTab;
      codeTabs.forEach((t) => t.classList.toggle('active', t === tab));
      codePanes.forEach((p) => p.classList.toggle('active', p.dataset.pane === key));
    });
  });

  // ---- Copy buttons ----
  document.querySelectorAll('[data-copy]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const target = document.querySelector(btn.dataset.copy);
      if (!target) return;
      try {
        await navigator.clipboard.writeText(target.textContent.trim());
        btn.textContent = 'Copied';
      } catch {
        const range = document.createRange();
        range.selectNodeContents(target);
        const sel = window.getSelection();
        sel.removeAllRanges();
        sel.addRange(range);
        btn.textContent = 'Selected';
      }
      setTimeout(() => { btn.textContent = 'Copy'; }, 1800);
    });
  });

  // ---- Lightbox ----
  const lb = document.getElementById('lightbox');
  const lbImg = document.getElementById('lb-img');
  const lbCap = document.getElementById('lb-cap');
  const closeLb = () => { if (lb) lb.hidden = true; };

  document.addEventListener('click', (e) => {
    const img = e.target.closest('.zoomable');
    if (img && lb && lbImg && lbCap) {
      lbImg.src = img.src;
      lbImg.alt = img.alt || '';
      lbCap.textContent = img.dataset.caption || img.alt || '';
      lb.hidden = false;
    } else if (e.target === lb || e.target.closest('.lb-close')) {
      closeLb();
    }
  });
  window.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeLb(); });

  // ---- Live GitHub Release metadata & direct download links ----
  const fmtMb = (bytes) => `${(bytes / 1048576).toFixed(1)} MB`;
  const fmtDate = (iso) => new Date(iso).toLocaleDateString('en-US', {
    day: 'numeric', month: 'short', year: 'numeric',
  });

  fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
    headers: { Accept: 'application/vnd.github+json' },
  })
    .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
    .then((rel) => {
      const version = (rel.tag_name || '').replace(/^v/, '');
      const asset = (rel.assets || []).find((a) => /agon-.*macos.*\.zip$/i.test(a.name))
        || (rel.assets || []).find((a) => /\.zip$/i.test(a.name));

      document.querySelectorAll('[data-release]').forEach((el) => {
        el.textContent = `Version ${version} · updated ${fmtDate(rel.published_at)}`;
      });
      document.querySelectorAll('[data-release-date]').forEach((el) => {
        el.textContent = `Version ${version}, published ${fmtDate(rel.published_at)}. Free and open source (MIT) for macOS 13+ on Apple Silicon.`;
      });
      if (asset) {
        document.querySelectorAll('[data-asset="macos"]').forEach((btn) => {
          btn.href = asset.browser_download_url;
        });
        document.querySelectorAll('[data-asset-meta="macos"]').forEach((el) => {
          el.textContent = `Apple Silicon · ${fmtMb(asset.size)}`;
        });
      }
    })
    .catch(() => {});

  // ---- GitHub stars badge ----
  fetch(`https://api.github.com/repos/${REPO}`)
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then((repo) => {
      const el = document.querySelector('[data-stars]');
      if (el && repo.stargazers_count > 0) {
        el.textContent = `★ ${repo.stargazers_count}`;
        el.hidden = false;
      }
    })
    .catch(() => {});
})();
