// Base browser scenarios in the real window: node --test tests/gui/base.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Rux, site, sleep, until } from './harness.mjs';

const urls = async rux => (await rux.state()).tabs.items.map(t => t.url);

test('base browser', { concurrency: 3 }, async t => {
  // Every scenario owns a window, a profile and a server, so they can run side by side.
  const scenario = (name, run) => t.test(name, { timeout: 60000 }, async () => {
    const web = await site(), rux = new Rux();
    try { await rux.start(); await run(rux, web); }
    finally { await rux.dispose(); web.close(); }
  });
  await Promise.all([
    scenario('links, back, forward, tabs and restore after exit and kill', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      await (await rux.page(web.url + '/one')).click('#two');
      await rux.wait(t => t.url === web.url + '/two' && t.back, 'link');
      await rux.shell.click('#back');
      await rux.wait(t => t.url === web.url + '/one' && t.forward, 'back');
      await rux.shell.click('#forward');
      await rux.wait(t => t.url === web.url + '/two' && !t.forward, 'forward');
      await rux.send('new');
      await rux.open(web.url + '/three', 'QA three');
      await rux.send('select', { id: 1 });
      const expected = [web.url + '/two', web.url + '/three'];
      await rux.restart();
      await rux.wait(t => t.title === 'QA two', 'restored after exit');
      assert.deepEqual(await urls(rux), expected);
      await rux.kill();
      await rux.start();
      await rux.wait(t => t.title === 'QA two', 'restored after kill');
      assert.deepEqual(await urls(rux), expected);
    }),

    scenario('a damaged tab list is kept in a file and reported', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      await rux.close();
      const damaged = rux.sql('SELECT session FROM startup')[0].session.slice(0, -4);
      rux.write('UPDATE startup SET session=?', damaged);
      await rux.start();
      assert.equal((await rux.tab()).error, 'session');
      assert.match(await rux.text('status'), /session-damaged/);
      await rux.open(web.url + '/two', 'QA two');
      const copies = readdirSync(rux.data).filter(f => f.startsWith('session-damaged-'));
      assert.equal(copies.length, 1);
      assert.equal(readFileSync(join(rux.data, copies[0]), 'utf8'), damaged);
    }),

    scenario('a crashed page, engine and panel recover without a restart', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      await rux.send('new');
      await rux.open(web.url + '/two', 'QA two');
      (await rux.page(web.url + '/two')).call('Page.crash').catch(() => {});
      await rux.wait(t => t.error === 'crashed', 'crash notice');
      await rux.shell.click('#reload');
      await rux.wait(t => !t.error, 'reloaded');
      await until(async () => await (await rux.page(web.url + '/two')).eval('document.title') === 'QA two', 'page works');

      const crashEngine = async () => { const old = rux.port('Web'); (await rux.webBrowser()).call('Browser.crash').catch(() => {}); return old; };
      const loads = web.hits.get('/two'), port = await crashEngine();
      await until(() => web.hits.get('/two') > loads && rux.port('Web') !== port, 'reopened by itself');
      await rux.wait(t => !t.error && t.title === 'QA two', 'healthy');
      await rux.send('select', { id: 1 });
      await rux.wait(t => t.title === 'QA one' && !t.error, 'other tab');
      await until(async () => await (await rux.page(web.url + '/one')).eval('document.title') === 'QA one', 'other page works');

      // A second failure in a row waits for the user instead of looping.
      await crashEngine();
      await rux.wait(t => t.error === 'crashed', 'second notice');
      await rux.shell.click('#reload');
      await rux.wait((t, s) => !t.error && !s.home, 'second reload');

      for (const method of ['Page.crash', 'Browser.crash']) {
        rux.shell.call(method).catch(() => {});
        await sleep(300);
        await rux.attach();
        await rux.open(web.url + '/three', 'QA three');
        await rux.open(web.url + '/one', 'QA one');
      }
    }),
    // Next scenario
  ]);
});
