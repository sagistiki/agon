// Subtle animated walnut-and-brass tactical board backdrop for the Agon hero.
(() => {
  const canvas = document.querySelector('.board-canvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  let w = 0, h = 0, dpr = Math.min(window.devicePixelRatio || 1, 2);
  let mx = 0.5, my = 0.5, smx = 0.5, smy = 0.5;

  const stones = Array.from({ length: 26 }, (_, i) => ({
    gx: (i * 7 + 3) % 19,
    gy: (i * 5 + 2) % 12,
    light: i % 2 === 0,
    phase: i * 0.7,
    speed: 0.4 + (i % 5) * 0.14,
  }));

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

  const draw = (t) => {
    smx += (mx - smx) * 0.04;
    smy += (my - smy) * 0.04;
    ctx.clearRect(0, 0, w, h);

    const cell = Math.max(54, Math.min(82, w / 16));
    const ox = (smx - 0.5) * -28;
    const oy = (smy - 0.5) * -22;

    // Subtle checkered squares
    const cols = Math.ceil(w / cell) + 2;
    const rows = Math.ceil(h / cell) + 2;
    for (let r = -1; r < rows; r++) {
      for (let c = -1; c < cols; c++) {
        if ((r + c) % 2 === 0) continue;
        const x = c * cell + ox;
        const y = r * cell + oy;
        const dx = (x + cell / 2 - w * 0.5) / (w * 0.58);
        const dy = (y + cell / 2 - h * 0.48) / (h * 0.58);
        const falloff = Math.max(0, 1 - (dx * dx + dy * dy));
        if (falloff <= 0.01) continue;
        ctx.fillStyle = `rgba(224, 194, 148, ${(0.032 * falloff).toFixed(4)})`;
        ctx.fillRect(x, y, cell, cell);
      }
    }

    // Hairline grid
    ctx.strokeStyle = 'rgba(224, 194, 148, 0.055)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let c = 0; c <= cols; c++) {
      const x = Math.round(c * cell + ox) + 0.5;
      ctx.moveTo(x, 0);
      ctx.lineTo(x, h);
    }
    for (let r = 0; r <= rows; r++) {
      const y = Math.round(r * cell + oy) + 0.5;
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
    }
    ctx.stroke();

    // Glowing Go / Checkers stones at intersections
    const sec = t * 0.001;
    for (const s of stones) {
      const x = (s.gx % Math.max(cols - 1, 1)) * cell + ox;
      const y = (s.gy % Math.max(rows - 1, 1)) * cell + oy;
      const dx = (x - w * 0.5) / (w * 0.52);
      const dy = (y - h * 0.5) / (h * 0.52);
      const dist = dx * dx + dy * dy;
      if (dist > 0.92 || dist < 0.14) continue;
      const pulse = 0.55 + 0.45 * Math.sin(sec * s.speed + s.phase);
      const alpha = (1 - dist) * 0.28 * pulse;
      const r = 6.5;

      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fillStyle = s.light
        ? `rgba(244, 236, 220, ${alpha.toFixed(3)})`
        : `rgba(134, 88, 56, ${(alpha * 1.4).toFixed(3)})`;
      ctx.fill();
      ctx.strokeStyle = `rgba(224, 194, 148, ${(alpha * 0.9).toFixed(3)})`;
      ctx.stroke();
    }

    if (!reduced) requestAnimationFrame(draw);
  };

  requestAnimationFrame(draw);
})();
