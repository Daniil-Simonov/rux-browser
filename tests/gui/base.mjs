// Base browser scenarios in the real window: node --test tests/gui/base.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { site, sleep, template, until } from './harness.mjs';

const urls = async rux => (await rux.state()).tabs.items.map(t => t.url);

test('base browser', { concurrency: 3 }, async t => {
  const profile = await template();
  t.after(() => profile.dispose());
  // Every scenario owns a window, a profile and a server, so they can run side by side.
  // RUX_ONLY=part of a name runs a single scenario.
  const only = process.env.RUX_ONLY;
  const scenario = (name, run) => t.test(name, { timeout: 60000, skip: !!only && !name.includes(only) }, async () => {
    const rux = profile.copy(), web = await site();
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
      await rux.openNew(web.url + '/three', 'QA three');
      await rux.send('select', { id: 1 });
      const expected = [web.url + '/two', web.url + '/three'];
      await rux.restart();
      await rux.wait(t => t.title === 'QA two', 'restored after exit');
      assert.deepEqual(await urls(rux), expected);
      assert.equal((await rux.state()).tabs.items[1].title, 'QA three', 'a tab that is not loaded yet has its name');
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
      await rux.openNew(web.url + '/two', 'QA two');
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

    scenario('a download outlives its tab and holds the window open', async (rux, web) => {
      const files = () => readdirSync(join(rux.data, 'Downloads'), { recursive: true, withFileTypes: true })
        .filter(f => f.isFile()).map(f => readFileSync(join(f.parentPath, f.name)));
      const item = async () => (await rux.state()).downloads?.[0];
      await rux.open(web.url + '/one', 'QA one');
      await rux.openNew(web.url + '/two', 'QA two');
      await (await rux.page(web.url + '/two')).click('#slow');
      await until(async () => (await item())?.state === 'pending', 'question');
      assert.equal((await rux.state()).tabs.items.length, 2);
      await rux.shell.click('.transfer .save');
      await until(async () => (await item())?.bytes > 0, 'progress');
      await rux.send('close', { id: 2 });
      await until(async () => (await rux.state()).tabs.items.length === 1, 'tab closed');
      const before = (await item()).bytes;
      await until(async () => (await item()).bytes > before, 'progress after the tab is closed');

      rux.pressClose();
      await rux.answer(2);
      await sleep(500);
      assert.equal(rux.exit, undefined, 'Cancel keeps the window');
      await until(async () => (await item()).state === 'completed', 'completed', 40000);
      assert.equal(files().length, 1);
      assert.equal(files()[0].length, 100 * 4096);
      // The hidden page goes away with its last transfer.
      await until(async () => (await rux.targets('Web')).every(t => t.url !== web.url + '/two'), 'page released');

      await rux.send('select', { id: 1 });
      await (await rux.page(web.url + '/one')).click('#slow');
      await until(async () => (await item())?.state === 'pending', 'second question');
      await rux.shell.click('.transfer .save');
      await until(async () => (await item())?.bytes > 0, 'second progress');
      rux.pressClose();
      await rux.answer(1);
      await until(() => rux.exit === 0, 'OK closes the window');
      await until(() => files().length === 1, 'the cancelled file is removed');
    }),

    scenario('unsaved edits survive a language change', async (rux, web) => {
      for (const n of ['one', 'two', 'three']) await rux[n === 'one' ? 'open' : 'openNew'](web.url + '/' + n, 'QA ' + n);
      const js = code => rux.shell.eval(code);
      const language = async () => { const old = (await rux.state()).prefs.language; await rux.shell.click('#language');
        await until(async () => (await rux.state()).prefs.language !== old, 'language'); };
      const type = (id, value) => js(`{const e=document.getElementById('${id}');e.value='${value}';e.dispatchEvent(new Event('input'));e.dispatchEvent(new Event('change'));}`);
      await rux.shell.click('#spaces');
      await until(() => js(`!spacePanel.hidden`), 'workspaces');
      await rux.shell.click('#spaceList button:nth-of-type(3)');
      await type('spaceName', 'Unsaved');
      await language();
      assert.equal(await js('spaceName.value'), 'Unsaved');
      await rux.shell.click('#spaceSubmit');
      await until(async () => (await rux.state()).spaces.items[0].label.name === 'Unsaved', 'renamed');

      await rux.shell.click('#split');
      await until(() => js(`!splitPanel.hidden`), 'split');
      const view = () => js(`[orientation.value,...[...paneList.children].map(r=>r.querySelector('input').checked+r.querySelector('select').value)]`);
      await js(`for(const c of paneList.querySelectorAll('input')) if(!c.checked) c.click()`);
      await type('orientation', 'rows');
      const draft = await view();
      await language();
      assert.deepEqual(await view(), draft);
      await rux.shell.click('#applySplit');
      await until(async () => { const s = (await rux.state()).tabs.split; return s?.rows && s.ids.length === 3; }, 'three panes applied');

      await rux.shell.click('#groups');
      await until(() => js(`!groupPanel.hidden`), 'groups');
      await type('groupName', 'Draft');
      await language();
      assert.equal(await js('groupName.value'), 'Draft');
    }),

    scenario('the address bar opens local servers and keeps rejected text', async (rux, web) => {
      const submit = text => rux.shell.eval(`address.focus();address.value=${JSON.stringify(text)};address.dispatchEvent(new Event('input'));bar.requestSubmit()`);
      const port = new URL(web.url).port;
      for (const host of ['127.0.0.1', 'localhost']) {
        await submit(`${host}:${port}/one`);
        await rux.wait(t => t.url === `http://${host}:${port}/one` && t.title === 'QA one', host);
      }
      await submit('name:secret@example.com');
      await rux.wait(t => t.error === 'invalid', 'rejected');
      assert.equal(await rux.shell.eval('address.value'), 'name:secret@example.com');
      await submit(`${web.url}/two`);
      await rux.wait(t => t.title === 'QA two' && !t.error, 'corrected');
      assert.equal(await rux.shell.eval('address.value'), web.url + '/two');
    }),

    scenario('an error page of the site is not a network failure', async (rux, web) => {
      await rux.open(web.url + '/missing', 'QA missing');
      await sleep(500);
      assert.equal((await rux.tab()).error, null);
      await rux.send('navigate', { value: 'http://127.0.0.1:9/closed' });
      await rux.wait(t => t.error === 'network' && t.url.endsWith('/closed'), 'refused');
      await rux.shell.click('#back');
      await rux.wait(t => t.title === 'QA missing' && !t.error, 'back');
    }),

    scenario('history and bookmarks', async (rux, web) => {
      const visits = () => rux.sql('SELECT url,title FROM visits ORDER BY id').map(v => [v.url.replace(web.url, ''), v.title]);
      await rux.open(web.url + '/one', 'QA one');
      const page = await rux.page(web.url + '/one');
      await until(() => visits().length === 1, 'first visit');
      for (let i = 0; i < 2; i++) { await rux.shell.click('#reload'); await sleep(500); }
      await page.eval(`history.pushState({},'','/spa');document.title='SPA'`, true);
      await rux.wait(t => t.url.endsWith('/spa') && t.title === 'SPA', 'in-page address');
      await sleep(2100);
      for (let i = 1; i <= 5; i++) { await page.eval(`history.replaceState({},'','/map${i}')`); await sleep(100); }
      await rux.wait(t => t.url.endsWith('/map5'), 'address rewritten');
      await page.eval(`location.hash='part'`, true);
      await rux.wait(t => t.url.endsWith('#part'), 'anchor');
      await rux.open(web.url + '/two', 'QA two');
      const expected = [['/one', 'QA one'], ['/spa', 'SPA'], ['/map5', 'SPA'], ['/two', 'QA two']];
      await until(() => visits().length >= 4, 'visits');
      assert.deepEqual(visits(), expected);

      await rux.shell.click('#bookmark');
      const rows = async count => until(async () => (await rux.state()).library?.rows.length === count, count + ' rows');
      await rows(1);
      await rux.shell.click('#library');
      await until(() => rux.shell.eval('!clearHistory.hidden'), 'clear button');
      await rux.shell.click('#clearHistory');
      await sleep(200);
      await rux.shell.click('#deskTitle');
      await rux.shell.click('#clearHistory');
      await sleep(200);
      assert.equal(visits().length, 4, 'one press only asks');
      await rux.shell.click('#bookmarks');
      await rows(1);
      const openBookmarks = async () => {
        await rux.shell.click('#library');
        await until(() => rux.shell.eval('!desk.hidden'), 'library');
        await rux.shell.click('#bookmarks');
      };
      await rux.restart();
      await rux.wait(t => t.title === 'QA two', 'restored');
      await sleep(300);
      assert.deepEqual(visits(), expected, 'restoring a tab is not a visit');
      await rux.shell.click('#library');
      await rows(4);
      await rux.shell.click('#rows .entry button:last-child');
      await rows(3);
      await rux.shell.click('#bookmarks');
      await rows(1);
      await rux.openNew(web.url + '/one', 'QA one');
      await openBookmarks();
      await rows(1);
      await rux.shell.click('#rows .openEntry');
      await rux.wait((t, s) => t.title === 'QA two' && !s.home && s.tabs.items.length === 2, 'bookmark opened');
      await openBookmarks();
      await rows(1);
      await rux.shell.click('#rows .entry button:last-child');
      await rows(0);
      await rux.shell.click('#history');
      await until(() => rux.shell.eval('!clearHistory.hidden'), 'clear button again');
      await rux.shell.click('#clearHistory');
      await rux.shell.click('#clearHistory');
      await rows(0);
      assert.deepEqual([visits(), await rux.shell.eval('clearHistory.hidden')], [[], true]);
    }),

    scenario('user links open tabs and script windows stay blocked', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      const page = await rux.page(web.url + '/one');
      await page.eval(`window.open('/popup')`);
      await rux.wait(t => t.error === 'popup', 'script window blocked');
      assert.equal((await rux.state()).tabs.items.length, 1);
      await page.click('#blank');
      await rux.wait((t, s) => t.url === web.url + '/blank' && t.title === 'QA blank' && s.tabs.items.length === 2, 'new tab');
      await rux.send('closeActive');
      await rux.wait(t => t.url === web.url + '/one', 'back to the first tab');
    }),

    scenario('plus opens a search line and Enter adds the tab', async (rux, web) => {
      const js = code => rux.shell.eval(code);
      const count = async () => (await rux.state()).tabs.items.length;
      const open = () => js('!newTab.hidden');
      const height = async () => (await rux.page(web.url + '/one')).eval('innerHeight');
      const key = (name, code) => rux.shell.call('Input.dispatchKeyEvent', { type: 'keyDown', key: name, code: name, windowsVirtualKeyCode: code, ...(name === 'Enter' ? { text: '\r' } : {}) });
      const plus = async () => { await rux.shell.click('#new'); await until(open, 'line'); };
      const closed = () => until(async () => !(await open()) && !(await rux.state()).draft, 'line closed');
      await rux.open(web.url + '/one', 'QA one');
      const full = await height();

      await plus();
      assert.deepEqual(await js('[home.hidden,document.activeElement.id]'), [true, 'newQuery'], 'no start page, the line is ready for typing');
      assert.equal(await count(), 1);
      await until(async () => await height() < full, 'the site stays on screen below the line');
      assert.equal(await js('document.querySelector("header").getBoundingClientRect().height'), await js('innerHeight'), 'the line is fully visible');
      await key('Enter', 13);
      await rux.shell.call('Input.insertText', { text: 'недописанный запрос' });
      await key('Escape', 27);
      await closed();
      await until(async () => await height() === full, 'full height again');
      await plus();
      assert.equal(await js('newQuery.value'), 'недописанный запрос', 'unsent text is kept');
      await rux.shell.click('.tab button');
      await closed();
      await plus();
      await rux.send('closeActive');
      await closed();
      assert.equal(await count(), 1);

      await plus();
      await rux.shell.call('Input.insertText', { text: 'name:secret@example.com' });
      await key('Enter', 13);
      await until(() => js('newError.textContent!==""'), 'rejected');
      assert.deepEqual([await count(), await js('newQuery.value')], [1, 'name:secret@example.com']);
      await js('focusNew()');
      await rux.shell.call('Input.insertText', { text: web.url + '/two' });
      await key('Enter', 13);
      await rux.wait((t, s) => t.title === 'QA two' && !s.draft && s.tabs.items.length === 2, 'tab after Enter');
      assert.deepEqual(await urls(rux), [web.url + '/one', web.url + '/two']);
      await plus();
      assert.equal(await js('newQuery.value'), '', 'sent text is gone');
      await rux.restart();
      await rux.wait(t => t.title === 'QA two', 'restored');
      assert.equal(await count(), 2);
    }),
    scenario('closed tabs, zoom, sound, whole screen and video above windows', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      await rux.openNew(web.url + '/two', 'QA two');
      await rux.send('closeActive');
      await rux.wait(t => t.title === 'QA one', 'closed');
      await rux.send('reopen');
      await rux.wait((t, s) => t.title === 'QA two' && s.tabs.items.length === 2, 'reopened');
      await rux.send('reopen');
      await rux.send('place', { index: 0 });
      await rux.wait(t => t.title === 'QA one', 'first tab');
      await rux.send('place', { index: 8 });
      await rux.wait(t => t.title === 'QA two', 'last tab');
      assert.equal((await urls(rux)).length, 2, 'nothing more to reopen');

      const page = await rux.page(web.url + '/two');
      const width = await page.eval('innerWidth');
      await rux.send('zoom', { step: 1 });
      await rux.wait(t => t.zoom === 110, 'zoom');
      await until(async () => await page.eval('innerWidth') < width, 'page is larger');
      assert.equal(await rux.text('zoom'), '110%');
      await rux.shell.click('#zoom');
      await until(async () => await page.eval('innerWidth') === width, 'zoom is back');

      const height = await page.eval('innerHeight');
      await rux.send('fullscreen');
      await until(async () => await page.eval('innerHeight===screen.height'), 'F11');
      await rux.send('fullscreen');
      await until(async () => await page.eval('innerHeight') === height, 'window again');
      await page.eval('document.querySelector("h1").requestFullscreen()', true);
      await until(async () => await page.eval('innerHeight===screen.height'), 'page on the whole screen');
      await page.eval('document.exitFullscreen()');
      await until(async () => await page.eval('innerHeight') === height, 'window after the page');

      await page.eval(`(async()=>{const a=new AudioContext(),o=a.createOscillator(),g=a.createGain();g.gain.value=.002;o.connect(g).connect(a.destination);o.start();await a.resume();
        const c=document.createElement('canvas');c.width=c.height=64;setInterval(()=>c.getContext('2d').fillRect(0,0,64,64),50);
        const v=document.createElement('video');v.muted=true;v.srcObject=c.captureStream();document.body.append(v);await v.play()})()`, true);
      await rux.wait(t => t.audio, 'sound mark');
      await rux.shell.click('.tab.active .sound');
      await rux.wait(t => t.muted, 'muted');
      await rux.send('pip');
      await until(() => page.eval('!!document.pictureInPictureElement'), 'video window');
      await rux.send('pip');
      await until(() => page.eval('!document.pictureInPictureElement'), 'video is back');
      await page.eval('document.querySelector("h1").requestFullscreen()', true);
      await until(async () => await page.eval('innerHeight===screen.height'), 'whole screen again');
      page.call('Page.crash').catch(() => {});
      await rux.wait(t => t.error === 'crashed', 'crash on the whole screen');
      await until(() => rux.shell.eval('document.visibilityState==="visible"&&innerWidth<screen.width'), 'the panel is back');
    }),
    scenario('look, links, passwords and translation follow the settings', async (rux, web) => {
      const js = code => rux.shell.eval(code);
      const set = (id, value) => js(`{const e=document.getElementById('${id}');typeof e.checked==='boolean'&&e.type==='checkbox'?e.checked=${JSON.stringify(value)}:e.value=${JSON.stringify(String(value))};e.dispatchEvent(new Event('change'))}`);
      const option = (name, value) => until(async () => JSON.stringify((await rux.state()).options[name]) === JSON.stringify(value), name);
      await rux.open(web.url + '/one', 'QA one');
      const page = await rux.page(web.url + '/one');
      const inner = () => page.eval('[innerWidth,innerHeight].join()');
      const [width, height] = (await inner()).split(',').map(Number);
      await rux.send('translate');
      await rux.wait(t => t.error === 'translate', 'local pages are not sent to the translator');
      await rux.send('settings');
      await until(() => js('!!document.getElementById("opt-left")'), 'settings');
      await set('opt-left', true);
      await option('left', true);
      await set('part-split', false);
      await option('hidden', ['split']);
      await set('opt-title', 'Мой старт');
      await option('title', 'Мой старт');
      await js(`linkList.value='Два | ${web.url}/two\\nплохо | file:///C:/a'`);
      await rux.shell.click('#saveLinks');
      assert.match(await js('linkStatus.textContent'), / 2$/);
      assert.equal((await rux.state()).options.links.length, 3);
      await js(`linkList.value='Два | ${web.url}/two'`);
      await rux.shell.click('#saveLinks');
      await option('links', [{ name: 'Два', url: web.url + '/two' }]);
      await rux.shell.click('#presets button');
      await until(async () => (await rux.state()).prefs.colors?.accent === '#8ab4ff', 'color set');
      await rux.shell.click('#clearPasswords');
      await rux.shell.click('#clearPasswords');
      await until(() => js('/удалены/.test(passwordStatus.textContent)'), 'passwords deleted');
      await rux.shell.click('#dismiss');
      await rux.send('reload');
      await rux.wait(t => !t.error, 'no notice');
      await until(async () => { const [w, h] = (await inner()).split(',').map(Number); return Math.abs(width - w - 220) < 2 && Math.abs(h - height - 40) < 40; }, 'page beside the tab column');
      assert.equal(await js('getComputedStyle(split).display'), 'none');
      // A click in the column reaches the panel while a page is on screen.
      await rux.openNew(web.url + '/two', 'QA two');
      await rux.shell.click('.tab:first-child button');
      await rux.wait(t => t.title === 'QA one', 'tab in the column');
      await rux.restart();
      await rux.wait(t => t.title === 'QA one', 'restored');
      assert.equal(await js('document.documentElement.hasAttribute("data-left")'), true);
      await rux.send('closeActive');
      await rux.send('closeActive');
      await until(() => js('!home.hidden'), 'start page');
      assert.deepEqual(await js('[startTitle.textContent,links.children.length]'), ['Мой старт', 1]);
      await rux.shell.click('#links button');
      await rux.wait(t => t.title === 'QA two', 'quick link');
    }),
    // Next scenario
  ]);
});
