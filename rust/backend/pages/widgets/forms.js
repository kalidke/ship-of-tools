// How the four small forms of a widget are drawn: a text, how far a job is, a line of numbers, a picture. Each is given the element it
// fills, the widget, the element's size in pixels and whether it is shown large, and draws it whole; nothing is kept between two draws.
(() => {
'use strict';
const SVG = 'http://www.w3.org/2000/svg';
const el = (tag, name, words) => { const e = document.createElement(tag); if (name) e.className = name; if (words != null) e.textContent = words; return e; };
const svg = (tag, set = {}, ...inside) => { const e = document.createElementNS(SVG, tag); for (const [k, v] of Object.entries(set)) e.setAttribute(k, v); e.append(...inside); return e; };
const clamp = (x, a, b) => Math.min(b, Math.max(a, x));

// A number as a person reads it: at most six digits that say something, an exponent only where it needs one, thousands apart.
function number(n) {
  const size = Math.abs(n);
  if (size !== 0 && !(size >= 1e-4 && size < 1e9)) return n.toExponential(3);
  const whole = size < 1 ? 0 : Math.floor(Math.log10(size)) + 1, text = n.toFixed(Math.max(0, 6 - whole)), [a, b = ''] = text.split('.'), rest = b.replace(/0+$/, '');
  return (whole > 4 ? a.replace(/\B(?=(\d{3})+$)/g, ',') : a) + (rest ? '.' + rest : '');
}
// No more exact than a pace is: past ten minutes to five of them, then to the hour, then to the day.
function left(secs) {
  const m = secs / 60, h = secs / 3600;
  return m < 10 ? `about ${Math.max(1, Math.round(m))} min left` : m < 90 ? `about ${Math.round(m / 5) * 5} min left` : h < 48 ? `about ${Math.round(h)} h left` : `about ${Math.round(h / 24)} days left`;
}
const withUnit = (node, unit) => { if (unit) node.append(el('small', '', unit)); return node; };
const size = (node, px) => { node.style.fontSize = px.toFixed(1) + 'px'; return node; };
let made = 0;

function value(at, w, { width, height }) {
  const text = [...w.text].length + (w.unit ? [...w.unit].length * .5 + 1 : 0), one = (width - 36) / Math.max(3, text) / .56;
  // on one line where that is still large, else on two
  const px = one >= 26 ? Math.min(one, height * .46, 120) : Math.min(clamp((width - 36) / Math.max(3, text / 2) / .62, 15, 26), height * .3);
  at.className = 'value'; at.replaceChildren(size(withUnit(el('span', '', w.text), w.unit), px));
}

function progress(at, w, { width, height }) {
  const part = w.of > 0 ? clamp(w.value / w.of, 0, 1) : 0, of = `${number(w.value)} of ${number(w.of)}`, percent = `${Math.floor(part * 100)}%`;
  const then = w.state === 'done' ? 'finished' : w.state === 'failed' ? 'stopped' : w.left ? left(w.left) : '';
  const say = el('div', 'say'), d = Math.min(height - 28, width * .4, 260);
  if (d < 74) {   // no room for a ring
    at.className = 'progress bar'; say.append(size(el('b', '', percent), clamp(height * .22, 16, 26)), el('span', '', then || of));
    const bar = el('i'); bar.style.setProperty('--done', `${part * 100}%`); at.replaceChildren(say, bar); return;
  }
  const id = `tone${++made}`, line = Math.max(6, d * .085), r = (d - line) / 2, round = 2 * Math.PI * r, mid = d / 2;
  const stops = ['--tone', '--tone2'].map((name, i) => { const s = svg('stop', { offset: i }); s.style.stopColor = `var(${name})`; return s; });
  const arc = svg('circle', { class: 'arc', cx: mid, cy: mid, r, 'stroke-width': line, 'stroke-dasharray': round, 'stroke-dashoffset': round * (1 - part), transform: `rotate(-90 ${mid} ${mid})` });
  arc.style.stroke = `url(#${id})`; if (!part) arc.style.stroke = 'none';
  const words = svg('text', { class: 'part-of', x: mid, y: mid + d * .083, 'font-size': d * .24 }, percent);
  at.className = 'progress';
  at.replaceChildren(svg('svg', { width: d, height: d, viewBox: `0 0 ${d} ${d}` }, svg('defs', {}, svg('linearGradient', { id, x1: 0, y1: 0, x2: 1, y2: 1 }, ...stops)), svg('circle', { class: 'round', cx: mid, cy: mid, r, 'stroke-width': line }), arc, words), say);
  const room = width - 40 - 20 - d;
  say.append(size(el('b', '', of), clamp(room / Math.max(6, of.length) / .56, 14, Math.min(34, d * .2)))); if (then) say.append(size(el('span', '', then), clamp(d * .1, 13, 18)));
}

function series(at, w, { width, height }) {
  const p = w.points, last = p.at(-1), id = `under${++made}`, big = clamp(Math.min(height * .2, width * .11), 18, 44);
  at.className = 'series';
  if (!p.length) { at.replaceChildren(el('div', 'last', 'no numbers yet')); return; }
  let low = Infinity, high = -Infinity; for (const v of p) { low = Math.min(low, v); high = Math.max(high, v); } const flat = high === low, span = flat ? 1 : high - low;
  const top = big + 22, foot = height - 14, x = (i) => p.length < 2 ? width / 2 : 2 + i * (width - 16) / (p.length - 1), y = (v) => flat ? (top + foot) / 2 : foot - (v - low) / span * (foot - top);
  const line = p.length < 2 ? '' : p.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join('');
  const stops = [[0, .42], [1, 0]].map(([offset, o]) => { const s = svg('stop', { offset, 'stop-opacity': o }); s.style.stopColor = 'var(--tone)'; return s; });
  const under = svg('path', { class: 'under', d: line && `${line}L${x(p.length - 1).toFixed(1)} ${height}L${x(0).toFixed(1)} ${height}Z` }); under.style.fill = `url(#${id})`;
  const dot = [x(p.length - 1), y(last)], ring = (name, r) => svg('circle', { class: name, cx: dot[0], cy: dot[1], r });
  const bound = (v, px) => { const b = el('span', 'bound', number(v)); b.style.top = `${px.toFixed(0)}px`; return b; };
  at.replaceChildren(svg('svg', { viewBox: `0 0 ${width} ${height}` }, svg('defs', {}, svg('linearGradient', { id, x1: 0, y1: 0, x2: 0, y2: 1 }, ...stops)), under, svg('path', { class: 'soft', d: line }), svg('path', { class: 'line', d: line }), ring('halo', 7), ring('end', 3)),
    size(withUnit(el('div', 'last', number(last)), w.unit), big), ...(flat || height < 110 ? [] : [bound(high, top - 20), bound(low, foot - 14)].filter((b, i) => Math.abs(parseFloat(b.style.top) + 8 - dot[1]) > 16 || dot[0] < width - 60)));
}

// The picture at `url`. The one that was there stays until the new one has come whole; `failed` is told where it cannot be drawn.
function image(at, url, failed) {
  at.className = 'image'; if (at.dataset.url === url) return; at.dataset.url = url;
  const next = [el('img', 'ground'), el('img')]; next[1].alt = '';
  next[1].onload = () => { if (at.dataset.url === url) at.replaceChildren(...next); }; next[1].onerror = () => { if (at.dataset.url === url) { delete at.dataset.url; failed(); } };
  for (const img of next) img.src = url;
}

window.Forms = { value, progress, series, image, number, el, svg, clamp };
})();
