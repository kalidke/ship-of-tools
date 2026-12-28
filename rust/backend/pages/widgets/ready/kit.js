// What every widget of the wall shares: a sharp canvas that follows its size, a clock that rests when nobody looks, the
// data as it comes, small WebGL helpers, colors. Plain script, no build, nothing from the internet. Use: kit.<name>.
(() => {
  const css = getComputedStyle(document.documentElement), v = (n) => css.getPropertyValue(n).trim();
  const color = { sky: v('--sky'), panel: v('--panel'), ink: v('--ink'), dim: v('--dim'), faint: v('--faint'), line: v('--line'),
    aqua: v('--aqua'), blue: v('--blue'), violet: v('--violet'), rose: v('--rose'), amber: v('--amber'), green: v('--green'), red: v('--red') };
  const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), lerp = (a, b, t) => a + (b - a) * t;
  const ease = (t) => { t = clamp(t); return t < .5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2; };
  // A number that glides to its target: s = kit.glide(0); s.to(5); s.step(dt); s.x
  const glide = (x, rate = 6) => ({ x, goal: x, to(g) { this.goal = g; }, step(dt) { this.x += (this.goal - this.x) * (1 - Math.exp(-rate * dt)); return this.x; } });
  // The same numbers at every load: const r = kit.random(7); r() in 0..1; r.normal()
  const random = (seed) => { let a = seed >>> 0; const r = () => { a = (a + 0x6D2B79F5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
    r.normal = () => Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r()); return r; };
  const rgb = (hex) => { const n = parseInt(hex.slice(1), 16); return [n >> 16 & 255, n >> 8 & 255, n & 255]; };
  const alpha = (hex, a) => `rgba(${rgb(hex).join(',')},${a})`;
  // A smooth scale of colors: const f = kit.ramp(['#..', '#..', ...]); f(0..1) -> [r, g, b]
  const ramp = (stops) => { const c = stops.map(rgb); return (t) => { t = clamp(t) * (c.length - 1); const i = Math.min(c.length - 2, Math.floor(t)), f = t - i; return [0, 1, 2].map((k) => Math.round(lerp(c[i][k], c[i + 1][k], f))); }; };
  const depth = ramp(['#3b2a8c', '#3f6fe0', '#35d0d8', '#9ff0a0', '#ffe08a', '#ff8a5c']);
  const heat = ramp(['#0a0f22', '#2b2a72', '#7a3aa8', '#e0567f', '#ffa65c', '#fff0c0']);

  const letters = Promise.all(['500 13px Sans', '600 13px Sans', '400 13px Mono'].map((f) => document.fonts.load(f))).catch(() => {}); // words drawn before they are here are drawn again
  let again = () => {}; // draws the still frame anew when a size changed
  // A canvas that fills `parent`, sharp on every screen; onsize(w, h) runs at the start and at every change of size.
  const canvas = (parent = document.body, onsize = () => {}, type = '2d') => {
    const el = document.createElement('canvas'); el.className = 'fill'; parent.appendChild(el);
    const me = { el, w: 0, h: 0, dpr: 1, ctx: type === '2d' ? el.getContext('2d') : null };
    const fit = () => { const b = parent.getBoundingClientRect(); me.dpr = Math.min(2, devicePixelRatio || 1); me.w = Math.max(1, b.width); me.h = Math.max(1, b.height);
      el.width = Math.round(me.w * me.dpr); el.height = Math.round(me.h * me.dpr); if (me.ctx) me.ctx.setTransform(me.dpr, 0, 0, me.dpr, 0, 0); onsize(me.w, me.h); again(); };
    new ResizeObserver(fit).observe(parent); fit(); letters.then(fit); return me;
  };

  // fn(seconds, dt) up to `fps` times a second while the widget is on the screen; one still frame at 6 s where the person asked
  // their system for less motion. ?still=SECONDS draws that moment and stops (for pictures).
  const still = new URLSearchParams(location.search).get('still');
  const loop = (fn, fps = 30) => {
    if (still !== null || matchMedia('(prefers-reduced-motion: reduce)').matches) { const at = Number(still ?? 6); const run = () => { for (let t = 0; t <= at; t += 1 / 30) fn(t, 1 / 30, t + 1 / 30 > at); }; run(); let asked = 0; again = () => { asked ||= setTimeout(() => { asked = 0; fn(at, 1 / 30, true); }, 16); };
      for (const e of ['resize', 'pointermove', 'pointerdown', 'pointerup', 'keydown', 'input', 'click', 'message']) addEventListener(e, () => again()); return; } // it stands still, and still answers a touch
    let seen = true, last = 0, t = 0; new IntersectionObserver((e) => { seen = e.at(-1).isIntersecting; }).observe(document.documentElement);
    const tick = (now) => { requestAnimationFrame(tick); if (!seen || document.hidden || now - last < 1000 / fps - 2) return; const dt = Math.min(.1, (now - last) / 1000); last = now; t += dt; fn(t, dt, true); };
    requestAnimationFrame(tick); setTimeout(() => { if (!t) fn(t = 1 / 30, 1 / 30, true); }, 60); // a tile not yet in view gets no frames: it has its first picture all the same
  };

  // The widget's data: `sample` until the wall sends some, then what it sends. on(data) runs at each.
  const data = (sample, on) => { on(sample); addEventListener('message', (e) => { if (e.data && e.data.widget) on(e.data.widget); }); };
  // An answer of the person, for a widget that asks: the wall says what it would do with it.
  const answer = (text) => parent.postMessage({ answer: text }, '*');

  // WebGL: const gl = kit.gl(c.el); const p = kit.program(gl, vertex, fragment) -> { use(), a: {name: place}, u: {name: place} }
  // For light that adds up over the page's background: gl.enable(gl.BLEND); gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE, gl.ZERO, gl.ONE), cleared to 0, 0, 0, 0.
  const gl = (el) => el.getContext('webgl', { antialias: true, alpha: true, premultipliedAlpha: true });
  const program = (g, vs, fs) => { const p = g.createProgram(); for (const [k, s] of [[g.VERTEX_SHADER, vs], [g.FRAGMENT_SHADER, fs]]) { const h = g.createShader(k); g.shaderSource(h, s); g.compileShader(h); if (!g.getShaderParameter(h, g.COMPILE_STATUS)) throw new Error(g.getShaderInfoLog(h)); g.attachShader(p, h); }
    g.linkProgram(p); if (!g.getProgramParameter(p, g.LINK_STATUS)) throw new Error(g.getProgramInfoLog(p)); const a = {}, u = {};
    for (let i = 0; i < g.getProgramParameter(p, g.ACTIVE_ATTRIBUTES); i++) { const n = g.getActiveAttrib(p, i).name; a[n] = g.getAttribLocation(p, n); }
    for (let i = 0; i < g.getProgramParameter(p, g.ACTIVE_UNIFORMS); i++) { const n = g.getActiveUniform(p, i).name.replace('[0]', ''); u[n] = g.getUniformLocation(p, n); }
    return { use: () => g.useProgram(p), a, u }; };
  const mat = { // 4 x 4, column by column, as WebGL reads them
    mul: (a, b) => { const o = new Float32Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k]; return o; },
    view: (fov, aspect, near, far) => { const f = 1 / Math.tan(fov / 2); return new Float32Array([f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, 2 * far * near / (near - far), 0]); },
    move: (x, y, z) => new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1]), size: (x, y = x, z = x) => new Float32Array([x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1]),
    turnX: (a) => { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]); },
    turnY: (a) => { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]); } };
  // Turning by hand: o = kit.orbit(el, {yaw, pitch, far}); o.step(dt) turns it slowly until a person takes it, and again 4 s after they let go.
  const orbit = (el, o = {}) => { const s = { yaw: o.yaw ?? .6, pitch: o.pitch ?? .35, far: o.far ?? 3, spin: o.spin ?? .18, free: 0 }; let held = null;
    el.addEventListener('pointerdown', (e) => { held = [e.clientX, e.clientY]; el.setPointerCapture(e.pointerId); });
    el.addEventListener('pointermove', (e) => { if (!held) return; s.yaw += (e.clientX - held[0]) * .008; s.pitch = clamp(s.pitch + (e.clientY - held[1]) * .008, -1.5, 1.5); held = [e.clientX, e.clientY]; });
    const drop = () => { held = null; s.free = 4; }; el.addEventListener('pointerup', drop); el.addEventListener('pointercancel', drop);
    el.addEventListener('wheel', (e) => { if (!e.ctrlKey && !document.documentElement.classList.contains('large')) return; e.preventDefault(); s.far = clamp(s.far * Math.exp(e.deltaY * .001), .8, 12); }, { passive: false });
    s.step = (dt) => { if (held) return; s.free -= dt; if (s.free <= 0) s.yaw += s.spin * dt; }; return s; };

  // Words on a canvas in the wall's letters: kit.text(ctx, 'loss', x, y, {size, color, weight, align, mono})
  const text = (c, s, x, y, o = {}) => { c.font = `${o.weight ?? 500} ${o.size ?? 13}px ${o.mono ? 'Mono' : 'Sans'}, system-ui, sans-serif`; c.fillStyle = o.color ?? color.ink; c.textAlign = o.align ?? 'left'; c.textBaseline = o.base ?? 'alphabetic'; c.fillText(s, x, y); return c.measureText(s).width; };
  // A stroke that glows without the slow shadowBlur: the same path three times, wide and faint to thin and bright.
  const glow = (c, path, hex, w = 2) => { c.lineJoin = c.lineCap = 'round'; for (const [k, a] of [[5, .08], [2.6, .18], [1, 1]]) { c.lineWidth = w * k; c.strokeStyle = alpha(hex, a); c.stroke(path); } };
  const left = (s) => s < 90 ? `${Math.max(0, Math.round(s))} s` : s < 5400 ? `${Math.round(s / 60)} min` : `${(s / 3600).toFixed(1)} h`;

  addEventListener('dblclick', () => parent.postMessage({ open: true }, '*'));
  addEventListener('message', (e) => { if (e.data && 'large' in e.data) document.documentElement.classList.toggle('large', e.data.large); });
  addEventListener('keydown', (e) => { if (e.key === 'Escape') parent.postMessage({ close: true }, '*'); });
  window.kit = { color, clamp, lerp, ease, glide, random, rgb, alpha, ramp, depth, heat, canvas, loop, data, answer, gl, program, mat, orbit, text, glow, left };
})();
