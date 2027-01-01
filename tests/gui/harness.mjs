// Drives a disposable copy of the real EXE through the WebView2 debugging port.
// The port is enabled only by the environment of the test process.
import { spawn, execFile } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

export const root = resolve(import.meta.dirname, '../..');
// Profiles are disposable. RUX_QA moves them to a faster disk: a slow one makes the scenarios late.
const qa = process.env.RUX_QA ?? join(root, '.qa');
export const sleep = ms => new Promise(done => setTimeout(done, ms));

const filters = ['[Adblock Plus 2.0]','/qa-ad.','/qa-popup$popup','##.qa-banner','127.0.0.1##[data-qa-ad]',''].join('\n');

export async function until(check, what, timeout = 25000) {
  const end = Date.now() + timeout;
  let last;
  for (;;) {
    try { const value = await check(); if (value) return value; last = value; }
    catch (error) { last = error; }
    if (Date.now() > end) throw new Error(`Timeout: ${what} (${last?.message ?? last})`);
    await sleep(60);
  }
}

export class Session {
  static async open(url) {
    const s = new Session();
    s.pending = new Map(); s.id = 0;
    s.socket = new WebSocket(url);
    s.socket.onmessage = ({ data }) => {
      const message = JSON.parse(data), waiter = s.pending.get(message.id);
      if (!waiter) return;
      s.pending.delete(message.id);
      message.error ? waiter.reject(new Error(message.error.message)) : waiter.resolve(message.result);
    };
    s.socket.onclose = () => { for (const w of s.pending.values()) w.reject(new Error('closed')); s.pending.clear(); };
    await new Promise((ok, fail) => { s.socket.onopen = ok; s.socket.onerror = () => fail(new Error('socket')); });
    return s;
  }
  call(method, params = {}) {
    return new Promise((resolve, reject) => {
      const id = ++this.id;
      const timer = setTimeout(() => { this.pending.delete(id); reject(new Error(method + ' timed out: ' + (params.expression ?? '').slice(0, 200))); }, 5000);
      const end = action => value => { clearTimeout(timer); action(value); };
      this.pending.set(id, { resolve: end(resolve), reject: end(reject) });
      this.socket.send(JSON.stringify({ id, method, params }));
    });
  }
  async eval(expression, userGesture = false) {
    const r = await this.call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  }
  async click(selector) {
    // The panel changes its size while it opens. Aim only when the element stays in place
    // and nothing covers it, otherwise the click lands elsewhere.
    let last;
    const point = await until(async () => {
      const now = await this.eval(`(()=>{const e=document.querySelector(${JSON.stringify(selector)});if(!e)return null;e.scrollIntoView({block:'nearest'});
        const r=e.getBoundingClientRect(),x=r.x+r.width/2,y=r.y+r.height/2,top=document.elementFromPoint(x,y);
        return top&&(e.contains(top)||top.contains(e))?{x,y}:null})()`);
      const same = now && last && now.x === last.x && now.y === last.y;
      last = now;
      return same && now;
    }, 'click ' + selector);
    for (const type of ['mousePressed', 'mouseReleased'])
      await this.call('Input.dispatchMouseEvent', { type, ...point, button: 'left', clickCount: 1 });
  }
  close() { this.socket.close(); }
}

export class Rux {
  constructor(dir) {
    mkdirSync(qa, { recursive: true });
    this.dir = dir ?? mkdtempSync(join(qa, 'auto-'));
    this.exe = join(this.dir, 'rux-browser.exe');
    if (!existsSync(this.exe)) copyFileSync(process.env.RUX_EXE ?? join(root, 'target/development/release/rux-browser.exe'), this.exe);
    this.data = join(this.dir, 'RuxData');
    // Fresh lists keep the tests away from the network.
    const lists = join(this.data, 'Filters');
    mkdirSync(lists, { recursive: true });
    for (const name of ['easylist', 'easyprivacy', 'ruadlist'])
      if (!existsSync(join(lists, name + '.txt'))) writeFileSync(join(lists, name + '.txt'), filters);
  }
  port(kind) { return readFileSync(join(this.data, kind, 'EBWebView', 'DevToolsActivePort'), 'utf8').split('\n')[0]; }
  async targets(kind) { return (await fetch(`http://127.0.0.1:${this.port(kind)}/json`)).json(); }
  async start() {
    for (const kind of ['Interface', 'Web']) rmSync(join(this.data, kind, 'EBWebView', 'DevToolsActivePort'), { force: true });
    this.exit = undefined;
    this.child = spawn(this.exe, [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0 --use-fake-device-for-media-stream' }, stdio: 'ignore' });
    this.child.on('exit', code => { this.exit = code; });
    return this.attach();
  }
  // Connects to a live panel, also after the previous one crashed.
  async attach() {
    this.shell?.close();
    await until(async () => {
      const target = (await this.targets('Interface')).find(t => t.url === 'https://rux.localhost/');
      const session = target && await Session.open(target.webSocketDebuggerUrl);
      try { await session.call('Runtime.evaluate', { expression: '1' }); } catch (error) { session?.close(); throw error; }
      return this.shell = session;
    }, 'shell', 20000);
    // Record every state pushed by Rust so tests can compare the model and the DOM.
    await until(() => this.shell.eval(`typeof window.render==='function'`), 'render');
    await this.shell.eval(`if(!window.__state){const draw=window.render;window.render=s=>{window.__state=s;draw(s)};} void 0`);
    await this.send('ready');
    await until(() => this.state(), 'first state');
    // The engine drops clicks that come before the first frame.
    await this.shell.eval('new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>setTimeout(done,50))))');
    return this;
  }
  send(op, args = {}) { return this.shell.eval(`window.ipc.postMessage(${JSON.stringify(JSON.stringify({ op, ...args }))})`); }
  state() { return this.shell.eval('window.__state'); }
  async tab() { const s = await this.state(); return s.tabs.items.find(t => t.id === s.tabs.active); }
  // Waits for a condition on the active tab: (tab, state) => boolean
  wait(check, what, timeout) {
    let last;
    return until(async () => { const s = await this.state(); const t = last = s.tabs.items.find(t => t.id === s.tabs.active); return check(t, s) && t; }, what, timeout)
      .catch(error => { throw new Error(`${error.message} ${JSON.stringify(last)}`); });
  }
  async open(url, title) {
    await this.send('navigate', { value: url });
    return this.wait(t => t.url === url && (!title || t.title === title), 'open ' + url);
  }
  async openNew(url, title) {
    await this.send('openNew', { value: url });
    return this.wait(t => t.url === url && t.title === title, 'new tab ' + url);
  }
  async page(url) {
    const target = await until(async () => (await this.targets('Web')).find(t => t.type === 'page' && t.url === url), 'page ' + url);
    const session = await Session.open(target.webSocketDebuggerUrl);
    // The address is listed before the document takes the place of the empty one.
    await until(() => session.eval(`location.href===${JSON.stringify(url)}&&document.readyState!=='loading'`), 'document ' + url);
    return session;
  }
  async webBrowser() {
    const info = await (await fetch(`http://127.0.0.1:${this.port('Web')}/json/version`)).json();
    return Session.open(info.webSocketDebuggerUrl);
  }
  text(id) { return this.shell.eval(`document.getElementById(${JSON.stringify(id)}).textContent`); }
  sql(query) {
    const db = new DatabaseSync(join(this.data, 'settings.sqlite3'), { readOnly: true, timeout: 3000 });
    try { return db.prepare(query).all(); } finally { db.close(); }
  }
  write(query, ...args) {
    const db = new DatabaseSync(join(this.data, 'settings.sqlite3'));
    try { db.prepare(query).run(...args); } finally { db.close(); }
  }
  // Same as the window close button: WM_CLOSE without /F.
  pressClose() { execFile('taskkill', ['/PID', String(this.child.pid)], () => {}); }
  // Presses a button of the native question owned by this window: 1 is OK, 2 is Cancel.
  answer(button) {
    const script = `Add-Type -Namespace Q -Name W -MemberDefinition '
      [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
      [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h, out int p);
      [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int m, IntPtr w, IntPtr l);'
      for($i=0;$i -lt 50;$i++){ $h=[IntPtr]::Zero
        while(($h=[Q.W]::FindWindowEx(0,$h,'#32770','Rux Browser')) -ne 0){ $p=0; [void][Q.W]::GetWindowThreadProcessId($h,[ref]$p)
          if($p -eq ${this.child.pid}){ [void][Q.W]::PostMessage($h,0x111,${button},0); exit 0 } }
        Start-Sleep -Milliseconds 100 }
      exit 1`;
    return new Promise((ok, fail) => execFile('powershell', ['-NoProfile', '-Command', script],
      error => error ? fail(new Error('no question from Rux')) : ok()));
  }
  // Types a path into the system window for choosing a file.
  choose(path) {
    const script = `Add-Type -Namespace Q -Name F -MemberDefinition '
      [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
      [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h, out int p);
      [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
      [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, int m, IntPtr w, string l);
      [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int m, IntPtr w, IntPtr l);'
      for($i=0;$i -lt 80;$i++){ $h=[IntPtr]::Zero
        while(($h=[Q.F]::FindWindowEx([IntPtr]::Zero,$h,'#32770',[NullString]::Value)) -ne [IntPtr]::Zero){ $p=0; [void][Q.F]::GetWindowThreadProcessId($h,[ref]$p)
          $e=[Q.F]::GetDlgItem($h,1148)
          if($p -eq ${this.child.pid} -and $e -ne [IntPtr]::Zero){ Start-Sleep -Milliseconds 500; [void][Q.F]::SendMessage($e,12,[IntPtr]::Zero,$env:RUX_PATH); [void][Q.F]::PostMessage($h,0x111,[IntPtr]1,[IntPtr]::Zero); exit 0 } }
        Start-Sleep -Milliseconds 100 }
      exit 1`;
    return new Promise((ok, fail) => execFile('powershell', ['-NoProfile', '-Command', script], { env: { ...process.env, RUX_PATH: path } },
      (error, _, text) => error ? fail(new Error('no file window from Rux ' + text)) : ok()));
  }
  // Brings a minimized window back, like a click in the taskbar.
  show() {
    const script = `Add-Type -Namespace Q -Name S -MemberDefinition '
      [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
      [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h, out int p);
      [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
      [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);'
      $h=[IntPtr]::Zero
      while(($h=[Q.S]::FindWindowEx([IntPtr]::Zero,$h,[NullString]::Value,[NullString]::Value)) -ne [IntPtr]::Zero){ $p=0; [void][Q.S]::GetWindowThreadProcessId($h,[ref]$p)
        if($p -eq ${this.child.pid} -and [Q.S]::IsIconic($h)){ [void][Q.S]::ShowWindow($h,9); exit 0 } }
      exit 1`;
    return new Promise((ok, fail) => execFile('powershell', ['-NoProfile', '-Command', script], error => error ? fail(error) : ok()));
  }
  async close() {
    this.shell?.close();
    if (this.exit !== undefined) return;
    this.pressClose();
    await until(() => this.exit !== undefined, 'exit after WM_CLOSE');
    await this.settle();
  }
  async kill() { this.shell?.close(); this.child.kill(); await until(() => this.exit !== undefined, 'kill'); await this.settle(); }
  // WebView2 helper processes outlive the window for a moment and hold the profile.
  async settle() {
    await Promise.all(['Interface', 'Web'].map(kind =>
      until(() => !existsSync(join(this.data, kind, 'EBWebView', 'lockfile')), kind + ' released', 15000)));
  }
  async restart() { await this.close(); return this.start(); }
  async dispose() {
    try { if (this.exit === undefined && this.child) await this.kill(); } catch { /* already gone */ }
    if (process.env.RUX_KEEP) return;
    try { rmSync(this.dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }); } catch { /* leave locked files in .qa */ }
  }
}

// The first page in a new WebView2 profile takes many seconds. Create the engine files once
// and give every scenario its own copy, without the Rux database.
export async function template() {
  const web = await site(), rux = new Rux();
  try {
    await rux.start();
    await rux.send('navigate', { value: web.url + '/one' });
    await rux.wait(t => t.title === 'QA one', 'first page', 40000);
    await rux.close();
  } finally { web.close(); }
  return {
    copy() {
      const next = new Rux();
      cpSync(rux.data, next.data, { recursive: true, filter: path => !/settings\.sqlite3|instance\.lock|GPUPersistentCache|\.tmp$/.test(path) });
      return next;
    },
    dispose: () => rux.dispose(),
  };
}

export async function site() {
  const hits = new Map();
  const server = createServer(async (request, response) => {
    const path = request.url;
    hits.set(path, (hits.get(path) ?? 0) + 1);
    if (path === '/small' || path === '/slow') {
      const blocks = path === '/small' ? 1 : 100;
      response.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Length': blocks * 4096, 'Content-Disposition': 'attachment; filename="rux-test.txt"' });
      for (let i = 0; i < blocks && !response.destroyed; i++) { response.write('Rux!'.repeat(1024)); if (blocks > 1) await sleep(100); }
      return response.end();
    }
    if (path === '/redirect') { response.writeHead(302, { Location: '/two' }); return response.end(); }
    const name = path.slice(1) || 'root';
    response.writeHead(path === '/missing' ? 404 : 200, { 'Content-Type': 'text/html; charset=utf-8' });
    // Leaves for another page before its own loading is over.
    if (name === 'hop') return response.end(`<!doctype html><title>QA hop</title><img src="/slow"><script>location.href='/two'</script>`);
    const ads = name === 'ads' ? '<p class="qa-banner" data-test>ad</p><p data-qa-ad data-test>ad</p><p data-test>text</p>' : '';
    response.end(`<!doctype html><title>QA ${name}</title><h1>${name}</h1>${ads}
      <a id="two" href="/two">two</a> <a id="blank" href="/blank" target="_blank">blank</a>
      <a id="small" href="/small">small</a> <a id="slow" href="/slow">slow</a> <a id="mail" href="mailto:a@b.c">mail</a>`);
  });
  await new Promise(done => server.listen(0, '127.0.0.1', done));
  return { url: `http://127.0.0.1:${server.address().port}`, hits, close: () => { server.closeAllConnections(); server.close(); } };
}
