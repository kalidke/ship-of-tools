// A page of one folder in headless Chrome, for the page's check: it serves the folder's files
// alone, records every request the page makes (to this server or anywhere else), every page or window it opens, every
// cookie and every storage it writes, and gives evaluate, click and type over the DevTools protocol.
//   const P = await open({ dir, file, sandbox, size, channel })   sandbox: serve the document as Ship of Tools' window
//                                                        does, in a sandbox that allows scripts and nothing else
//                                                        channel: a stand-in for Ship of Tools' page channel, (request
//                                                        as parsed JSON, path) => [status, answer], or a promise of it; it
//                                                        answers a POST to the page's own address, and P.posted keeps each request
//                                                        pages: (path) => a web page's text or null, for pages outside the
//                                                        folder, served in the sandbox Ship of Tools serves a framed page in
//                                                        first: a script run in each page before any of its own
//                                                        flags: more of Chrome's own
//   await P.evaluate(expression)   P.click(selector)   P.over(selector)   P.mouse(event)   P.touch(type, [points])   P.type(text)   P.key(name, { shift, ctrl, alt, meta, repeat, held })   held: repeats before the release   P.shot(file)
//   P.requests   P.opened   P.log   P.close()
// Needs node 22 and chrome-headless-shell (the one under ~/.cache/puppeteer, or CHROME).
import http from 'node:http'; import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import { spawn } from 'node:child_process';
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png' };
const pause = (ms) => new Promise((ok) => setTimeout(ok, ms));
// A browser never outlives the script that opened it: one that throws, exits or is signaled before close() is stopped too. It is
// stopped with the processes it started (a group of their own, but on Windows), which would go on writing to its profile for a moment.
const live = new Map(), GROUP = process.platform !== 'win32';
const stop = (p) => { try { if (GROUP) process.kill(-p.pid, 'SIGKILL'); else p.kill('SIGKILL'); } catch (_) {} live.delete(p); };
const stopAll = () => { for (const [p, profile] of live) { stop(p); try { fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 }); } catch (_) {} } };
process.once('exit', stopAll);
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.once(signal, () => { stopAll(); process.exit(1); });

export async function open({ dir, file = 'index.html', sandbox = false, size = [1400, 1000], channel = null, pages = () => null, first = '', flags = [] }) {
  const served = [], missing = [], posted = [], page = '/' + file.split('?')[0];
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://x'), f = path.join(dir, decodeURIComponent(url.pathname));
    served.push(req.method + ' ' + url.pathname);
    if (channel && req.method === 'POST' && url.pathname === page) {
      let body = ''; req.on('data', (c) => { body += c; });
      req.on('end', async () => { let q = null; try { q = JSON.parse(body); } catch (_) {} posted.push(q); const [status, answer] = await channel(q, url.pathname);
        res.writeHead(status, { 'content-type': 'application/json', 'cache-control': 'no-store' }); res.end(JSON.stringify(answer)); });
      return;
    }
    const framed = req.method === 'GET' ? pages(url.pathname) : null;
    if (framed !== null) { res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-cache', 'content-security-policy': 'sandbox allow-scripts allow-downloads allow-popups allow-forms allow-modals', 'access-control-allow-origin': '*' }); res.end(framed); return; }
    if (req.method !== 'GET' || !f.startsWith(dir + path.sep) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) { missing.push(req.method + ' ' + url.pathname); res.writeHead(404); res.end(); return; }
    res.writeHead(200, { 'content-type': TYPES[path.extname(f)] || 'application/octet-stream', 'cache-control': 'no-store', ...(sandbox ? { 'content-security-policy': 'sandbox allow-scripts' } : {}) });
    fs.createReadStream(f).pipe(res);
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const shells = fs.globSync(path.join(os.homedir(), '.cache/puppeteer/chrome-headless-shell/*/*/chrome-headless-shell'));
  const chrome = process.env.CHROME || shells.sort().at(-1);
  if (!chrome) throw new Error('Set CHROME to a Chrome executable.');
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'projects-page-'));
  const proc = spawn(chrome, ['--headless', '--no-first-run', `--user-data-dir=${profile}`, '--remote-debugging-port=0', '--remote-debugging-address=127.0.0.1', `--window-size=${size[0]},${size[1]}`, ...flags, 'about:blank'], { stdio: 'ignore', detached: GROUP });
  live.set(proc, profile);
  let port = null;
  for (let i = 0; i < 3000 && !port; i++) { await pause(10); try { port = fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').split('\n')[0]; } catch (_) {} }
  if (!port) throw new Error('Chrome did not start');
  const version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
  const ws = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((ok) => ws.addEventListener('open', ok));
  let seq = 0; const pending = new Map(), log = [], requests = [], opened = [], storage = [];
  let session = '';
  ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); m.error ? p.no(new Error(m.error.message)) : p.ok(m.result); return; }
    if (m.method === 'Target.targetCreated' && m.params.targetInfo.type === 'page' && session) opened.push(m.params.targetInfo.url);
    if (m.method === 'Network.requestWillBeSent') requests.push({ method: m.params.request.method, url: m.params.request.url, type: m.params.type || '' });
    if (m.method === 'Network.webSocketCreated') requests.push({ method: 'WEBSOCKET', url: m.params.url, type: 'WebSocket' });
    if (m.method === 'DOMStorage.domStorageItemAdded') storage.push(m.params.key);
    if (m.method === 'Runtime.consoleAPICalled') log.push(m.params.type + ': ' + m.params.args.map((a) => a.value ?? a.description ?? '').join(' '));
    if (m.method === 'Runtime.exceptionThrown') log.push('exception: ' + (m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text));
  });
  let gone = false; ws.addEventListener('close', () => { gone = true; for (const p of pending.values()) p.no(new Error('the browser is gone')); pending.clear(); });
  const raw = (method, params = {}, sid = session) => new Promise((ok, no) => { if (gone) { no(new Error('the browser is gone')); return; } const id = ++seq; pending.set(id, { ok, no }); ws.send(JSON.stringify({ id, method, params, ...(sid ? { sessionId: sid } : {}) })); });
  await raw('Target.setDiscoverTargets', { discover: true }, '');
  const { targetId } = await raw('Target.createTarget', { url: 'about:blank' }, '');
  session = (await raw('Target.attachToTarget', { targetId, flatten: true }, '')).sessionId;
  for (const d of ['Runtime', 'Network', 'Page', 'DOMStorage']) await raw(d + '.enable');
  await raw('Emulation.setDeviceMetricsOverride', { width: size[0], height: size[1], deviceScaleFactor: 1, mobile: false });
  if (first) await raw('Page.addScriptToEvaluateOnNewDocument', { source: first });
  const origin = `http://127.0.0.1:${server.address().port}`;
  await raw('Page.navigate', { url: `${origin}/${file}` });
  const evaluate = async (expression) => {
    const r = await raw('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  for (let i = 0; i < 1000; i++) { try { if (await evaluate(`location.href !== 'about:blank' && document.readyState === 'complete'`)) break; } catch (_) {} await pause(10); }
  // a click where a person would click: the middle of the element, scrolled into view; over moves the mouse there and presses nothing
  const over = (selector) => click(selector, ['mouseMoved']);
  async function click(selector, steps = ['mousePressed', 'mouseReleased']) {
    const at = await evaluate(`(() => { const e = document.querySelector(${JSON.stringify(selector)}); if (!e) return null; e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
    if (!at) throw new Error('nothing to click: ' + selector);
    for (const type of steps) await raw('Input.dispatchMouseEvent', { type, x: at[0], y: at[1], ...(type === 'mouseMoved' ? {} : { button: 'left', clickCount: 1 }) });
    await pause(60);
  }
  const mouse = async (event) => { await raw('Input.dispatchMouseEvent', event); };
  const touch = async (type, touchPoints = []) => { await raw('Input.dispatchTouchEvent', { type, touchPoints }); };
  const type = async (text) => { await raw('Input.insertText', { text }); await pause(30); };
  const KEYS = { Enter: [13, '\r'], Escape: [27, ''], Tab: [9, ''], ' ': [32, ' '], ArrowLeft: [37, ''], ArrowUp: [38, ''], ArrowRight: [39, ''], ArrowDown: [40, ''], PageUp: [33, ''], PageDown: [34, ''], Insert: [45, ''], Delete: [46, ''], ...Object.fromEntries([...Array(12)].map((_, i) => ['F' + (i + 1), [112 + i, '']])) };
  // a key as a person presses it: with Shift, Ctrl, Alt or Cmd held, or as a key held down repeats
  async function key(name, { shift = false, ctrl = false, alt = false, meta = false, repeat = false, held = 0 } = {}) {
    const [code, text] = KEYS[name] || [name.toUpperCase().charCodeAt(0), name];
    const bits = (alt ? 1 : 0) | (ctrl ? 2 : 0) | (meta ? 4 : 0) | (shift ? 8 : 0), mods = bits ? { modifiers: bits } : {};
    await raw('Input.dispatchKeyEvent', { type: 'keyDown', key: name, windowsVirtualKeyCode: code, text, autoRepeat: repeat, ...mods });
    for (let i = 0; i < held; i++) await raw('Input.dispatchKeyEvent', { type: 'keyDown', key: name, windowsVirtualKeyCode: code, text, autoRepeat: true, ...mods });
    await raw('Input.dispatchKeyEvent', { type: 'keyUp', key: name, windowsVirtualKeyCode: code, ...mods });
    await pause(60);
  }
  const cookies = async () => (await raw('Network.getCookies', { urls: [origin] })).cookies;
  // a picture of the page as it is now, whole length, into a PNG file
  async function shot(file) {
    const h = await evaluate('Math.ceil(document.documentElement.scrollHeight)');
    const r = await raw('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: size[0], height: Math.min(h, 6000), scale: 1 } });
    fs.writeFileSync(file, Buffer.from(r.data, 'base64'));
  }
  async function close() {
    const ended = proc.exitCode !== null || proc.signalCode !== null ? null : new Promise((ok) => proc.once('exit', ok));
    try { ws.close(); } catch (_) {} stop(proc); server.close(); await ended;
    for (let i = 0; i < 100; i++) { try { fs.rmSync(profile, { recursive: true, force: true }); return; } catch (_) { await pause(20); } }
  }
  return { origin, evaluate, click, over, mouse, touch, type, key, cookies, shot, close, requests, opened, storage, served, missing, posted, log, pause };
}
