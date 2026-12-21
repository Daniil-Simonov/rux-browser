// Update from a local server. Needs a test build:
// cargo build --release --locked --features update-test --target-dir target/update-test
// RUX_EXE=target/update-test/release/rux-browser.exe node --test tests/gui/update.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { Rux, site, until } from './harness.mjs';

test('Rux updates itself and keeps the profile', { timeout: 90000 }, async () => {
  const rux = new Rux(), web = await site();
  // The same program with a mark at the end is a different file that still runs.
  const own = readFileSync(rux.exe), file = Buffer.concat([own, Buffer.from('next version')]);
  let digest = 'sha256:' + '0'.repeat(64), status = 404;
  const server = createServer((request, response) => {
    if (request.url === '/latest') {
      response.writeHead(status);
      return response.end(JSON.stringify({ tag_name: 'v99.0.0', assets: [{ name: 'rux-browser.exe', digest, browser_download_url: base + '/files/v99.0.0/rux-browser.exe' }] }));
    }
    response.end(file);
  });
  await new Promise(done => server.listen(0, '127.0.0.1', done));
  const base = `http://127.0.0.1:${server.address().port}`;
  process.env.RUX_UPDATE_TEST = base;
  const stage = name => until(async () => (await rux.state()).update.stage === name, name);
  let next;
  try {
    await rux.start();
    await rux.send('navigate', { value: web.url + '/one' });
    await rux.wait(t => t.title === 'QA one', 'page', 40000);
    await rux.send('update');
    await stage('unreachable');
    status = 200;
    await rux.send('update');
    await stage('available');
    await rux.shell.click('#update');
    await stage('failed');
    assert.ok(readFileSync(rux.exe).equals(own), 'a wrong checksum changes nothing');

    digest = 'sha256:' + createHash('sha256').update(file).digest('hex');
    await rux.send('update');
    await stage('available');
    await rux.shell.click('#update');
    await stage('ready');
    assert.ok(readFileSync(rux.exe).equals(file));
    assert.ok(existsSync(join(rux.dir, 'rux-browser.old.exe')));
    await rux.shell.click('#update');
    await until(() => rux.exit === 0, 'the old version is closed', 20000);
    await rux.attach();
    await rux.wait(t => t.title === 'QA one', 'tabs in the new version', 30000);
    const system = await rux.webBrowser();
    next = (await system.call('SystemInfo.getProcessInfo')).processInfo.find(p => p.type === 'browser').id;
    assert.ok(!existsSync(join(rux.dir, 'rux-browser.old.exe')), 'the old file is removed');
  } finally {
    // The new version is not a child of this test. Close it by its own window button.
    const { execFileSync } = await import('node:child_process');
    try { execFileSync('powershell', ['-NoProfile', '-Command', `Get-Process rux-browser | Where-Object Path -eq '${rux.exe}' | ForEach-Object { [void]$_.CloseMainWindow() }`]); } catch { /* not started */ }
    if (next) await until(() => { try { process.kill(next, 0); return false; } catch { return true; } }, 'engine stopped', 20000);
    await rux.dispose(); web.close(); server.closeAllConnections(); server.close();
  }
});
