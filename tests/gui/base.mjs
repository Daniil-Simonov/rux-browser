// Base browser scenarios in the real window: node --test tests/gui/base.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash, generateKeyPairSync } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Session, site, sleep, template, until } from './harness.mjs';

const urls = async rux => (await rux.state()).tabs.items.map(t => t.url);

test('base browser', { concurrency: Number(process.env.RUX_WINDOWS ?? 3) }, async t => {
  const profile = await template();
  t.after(() => profile.dispose());
  // Every scenario owns a window, a profile and a server, so they can run side by side.
  // RUX_ONLY=part of a name runs a single scenario.
  const only = process.env.RUX_ONLY;
  const scenario = (name, run) => t.test(name, { timeout: 150000, skip: !!only && !name.includes(only) }, async () => {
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
      const language = async () => { const old = (await rux.state()).prefs.language; await rux.send('language');
        await until(async () => (await rux.state()).prefs.language !== old, 'language'); };
      const type = (id, value) => js(`{const e=document.getElementById('${id}');e.value='${value}';e.dispatchEvent(new Event('input'));e.dispatchEvent(new Event('change'));}`);
      await rux.send('spaces');
      await until(() => js(`!spacePanel.hidden`), 'workspaces');
      await rux.shell.click('#spaceList button:nth-of-type(3)');
      await type('spaceName', 'Unsaved');
      await language();
      assert.equal(await js('spaceName.value'), 'Unsaved');
      await rux.shell.click('#spaceSubmit');
      await until(async () => (await rux.state()).spaces.items[0].label.name === 'Unsaved', 'renamed');

      await rux.send('splitPanel');
      await until(() => js(`!splitPanel.hidden`), 'split');
      const view = () => js(`[orientation.value,...[...paneList.children].map(r=>r.querySelector('input').checked+r.querySelector('select').value)]`);
      await js(`for(const c of paneList.querySelectorAll('input')) if(!c.checked) c.click()`);
      await type('orientation', 'rows');
      const draft = await view();
      await language();
      assert.deepEqual(await view(), draft);
      await rux.shell.click('#applySplit');
      await until(async () => { const s = (await rux.state()).tabs.split; return s?.rows && s.ids.length === 3; }, 'three panes applied');

      await rux.send('groups');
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

      const star = () => rux.shell.eval('bookmark.getAttribute("aria-pressed")');
      for (const on of ['true', 'false', 'true']) {
        await rux.shell.click('#bookmark');
        await until(async () => await star() === on, 'star ' + on);
        assert.equal(rux.sql('SELECT url FROM bookmarks').length, on === 'true' ? 1 : 0);
      }
      await rux.send('library', { list: 'bookmarks', page: 0 });
      const rows = async count => until(async () => (await rux.state()).library?.rows.length === count, count + ' rows');
      await rows(1);
      await rux.send('library', { list: 'history', page: 0 });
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
        await rux.send('library', { list: 'history', page: 0 });
        await until(() => rux.shell.eval('!desk.hidden'), 'library');
        await rux.shell.click('#bookmarks');
      };
      await rux.restart();
      await rux.wait(t => t.title === 'QA two', 'restored');
      await sleep(300);
      assert.deepEqual(visits(), expected, 'restoring a tab is not a visit');
      await rux.send('library', { list: 'history', page: 0 });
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

    scenario('a click survives changes that come while the button is down', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      await rux.openNew(web.url + '/two', 'QA two');
      await rux.send('library', { list: 'history', page: 0 });
      await until(async () => (await rux.state()).library?.rows.length === 2, 'history');
      const press = async (selector, button) => {
        const point = await rux.shell.eval(`(r=>({x:r.x+r.width/2,y:r.y+r.height/2}))(document.querySelector('${selector}').getBoundingClientRect())`);
        await rux.shell.call('Input.dispatchMouseEvent', { type: 'mousePressed', ...point, button: 'left', clickCount: 1 });
        await rux.shell.eval('window.render(structuredClone(window.__state))');
        await sleep(60);
        await rux.shell.call('Input.dispatchMouseEvent', { type: 'mouseReleased', ...point, button: 'left', clickCount: 1 });
      };
      await sleep(300);
      await press('#rows .entry button:last-child');
      await until(async () => (await rux.state()).library.rows.length === 1, 'removed');
      await rux.send('dismiss');
      await sleep(300);
      await press('.tab button');
      await rux.wait(t => t.title === 'QA one', 'first tab chosen');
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
      // An address rejected after the line was closed opens it again in full.
      await rux.shell.click('#newClose');
      await closed();
      await rux.send('openNew', { value: 'name:secret@example.com' });
      await until(async () => await open() && await js('document.querySelector("header").getBoundingClientRect().height===innerHeight'), 'the whole line');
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
      await until(() => page.eval('document.querySelector("h1").requestFullscreen().then(()=>true,()=>false)', true), 'whole screen');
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
      // The engine refuses for a few milliseconds while the video window is closing.
      await until(() => page.eval('document.querySelector("h1").requestFullscreen().then(()=>true,()=>false)', true), 'whole screen allowed');
      await until(async () => await page.eval('innerHeight===screen.height'), 'whole screen again');
      page.call('Page.crash').catch(() => {});
      await rux.wait(t => t.error === 'crashed', 'crash on the whole screen');
      await until(() => rux.shell.eval('document.visibilityState==="visible"&&innerWidth<screen.width'), 'the panel is back');
    }),
    scenario('extensions are installed after a question, work, open pages and go away', async (rux, web) => {
      const js = code => rux.shell.eval(code), folder = join(rux.dir, 'source');
      mkdirSync(folder);
      const write = (name, text) => writeFileSync(join(folder, name), text);
      write('manifest.json', JSON.stringify({ manifest_version: 3, name: 'QA extension', version: '1.0', action: { default_popup: 'popup.html' }, options_page: 'options.html',
        content_scripts: [{ matches: ['http://127.0.0.1/*'], js: ['mark.js'], run_at: 'document_end' }] }));
      write('mark.js', 'document.documentElement.dataset.mark="on"');
      write('popup.html', '<!doctype html><title>QA popup</title><body style="width:300px;height:200px;margin:0">popup');
      write('options.html', '<!doctype html><title>QA options</title>options');
      const items = async () => (await rux.state()).extensions?.items ?? [];
      const mark = async () => { await rux.send('dismiss'); await rux.send('reload'); await sleep(400); return (await rux.page(web.url + '/one')).eval('document.documentElement.dataset.mark??""'); };
      const stored = () => readdirSync(join(rux.data, 'Extensions'));
      await rux.open(web.url + '/one', 'QA one');

      await rux.shell.click('#extensions');
      await until(() => js('!!document.getElementById("extensionValue")'), 'panel');
      await js(`extensionValue.value='C:/missing/folder'`);
      await rux.shell.click('#extensionInstall');
      await until(() => js('extensionStatus.textContent!==""'), 'wrong source');
      const install = async () => { await until(() => js('!extensionInstall.disabled'), 'ready'); await js(`extensionValue.value=${JSON.stringify(folder)}`); await rux.shell.click('#extensionInstall'); };
      await install();
      await rux.answer(2);
      await until(async () => !(await rux.state()).extensions.busy && stored().length === 0, 'refused');
      assert.deepEqual(await items(), []);
      await install();
      await rux.answer(1);
      await until(async () => (await items())[0]?.enabled === true, 'installed');
      assert.equal((await items())[0].name, 'QA extension');
      await until(async () => await mark() === 'on', 'content script');

      await rux.send('extensions');
      await rux.shell.click('.openPopup');
      const target = title => until(async () => (await rux.targets('Web')).find(t => t.title === title), title);
      assert.match((await target('QA popup')).url, /^chrome-extension:/);
      await rux.shell.click('.openOptions');
      await target('QA options');
      await until(async () => !(await rux.targets('Web')).some(t => t.title === 'QA popup'), 'one page at a time');

      await rux.shell.click('.item input');
      await until(async () => (await items())[0].enabled === false, 'off');
      await until(async () => await mark() === '', 'no script');
      await rux.restart();
      await rux.send('extensions');
      await until(async () => (await items())[0]?.enabled === false, 'still off after a restart');
      await rux.shell.click('.item input');
      await until(async () => (await items())[0].enabled === true, 'on');
      await until(async () => await mark() === 'on', 'script again');

      await rux.send('extensions');
      await rux.shell.click('.removeItem');
      await sleep(200);
      assert.equal((await items()).length, 1, 'one press only asks');
      await rux.shell.click('.removeItem');
      await until(async () => (await items()).length === 0, 'removed');
      assert.deepEqual([stored(), rux.sql('SELECT id FROM extensions')], [[], []]);
      await until(async () => await mark() === '', 'gone');

      // A CRX3 package: a header with the key and an ordinary archive after it.
      const archive = join(rux.dir, 'source.zip'), crx = join(rux.dir, 'source.crx');
      execFileSync(join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-a', '-cf', archive, '-C', folder, '.']);
      const { publicKey } = generateKeyPairSync('rsa', { modulusLength: 2048 }), key = publicKey.export({ type: 'spki', format: 'der' });
      const hash = createHash('sha256').update(key).digest().subarray(0, 16);
      const number = value => { const out = []; for (; value > 127; value >>>= 7) out.push(value & 127 | 128); return Buffer.from([...out, value]); };
      const field = (tag, data) => Buffer.concat([number(tag << 3 | 2), number(data.length), data]);
      const header = Buffer.concat([field(2, field(1, key)), field(10000, field(1, hash))]), sizes = Buffer.alloc(8);
      sizes.writeUInt32LE(3, 0); sizes.writeUInt32LE(header.length, 4);
      writeFileSync(crx, Buffer.concat([Buffer.from('Cr24'), sizes, header, readFileSync(archive)]));
      await rux.send('extension', { action: { kind: 'add', value: crx } });
      await rux.answer(1);
      await until(async () => (await items())[0]?.enabled === true, 'package installed');
      assert.equal((await items())[0].id, [...hash].map(b => String.fromCharCode(97 + (b >> 4), 97 + (b & 15))).join(''), 'the id comes from the key');
      assert.equal(stored().length, 1, 'the archive is gone');
    }),
    scenario('menu, suggestions, wallpaper and window buttons', async (rux, web) => {
      const js = code => rux.shell.eval(code);
      const target = async () => (await rux.targets('Interface')).find(t => t.url.endsWith('popup.html'));
      const popup = async () => Session.open((await target()).webSocketDebuggerUrl);
      const view = await popup();
      await until(() => js('!!document.querySelector("#scene svg")'), 'wallpaper');
      assert.equal(await js('document.documentElement.hasAttribute("data-custom")'), true, 'colors match the wallpaper');
      await rux.shell.click('#customize');
      await rux.shell.click('#scenes [data-scene=winter]');
      await until(async () => (await rux.state()).options.backdrop === 'winter', 'other wallpaper');
      await rux.shell.click('#lookClose');
      await rux.shell.click('#addLink button');
      await js(`linkName.value='Один';linkUrl.value='${web.url}/one'`);
      await rux.shell.click('#linkSave');
      await until(async () => (await rux.state()).options.links.length === 6, 'link added');

      await rux.open(web.url + '/one', 'QA one');
      await rux.openNew(web.url + '/two', 'QA two');
      await rux.shell.click('#menu');
      await until(async () => (await rux.state()).menu && await view.eval('document.visibilityState==="visible"&&!menuList.hidden'), 'menu');
      assert.equal(await view.eval('menuList.scrollHeight<=innerHeight||document.body.scrollHeight>innerHeight'), true);
      await view.click('[data-op=togglePin]');
      await rux.wait((t, s) => t.pinned && !s.menu, 'chosen in the menu');
      await rux.send('togglePin');

      const type = text => js(`address.focus();address.value=${JSON.stringify(text)};address.dispatchEvent(new Event('input'))`);
      await type('qa one');
      await until(() => view.eval('document.visibilityState==="visible"&&suggestList.children.length>1&&!suggestList.hidden'), 'suggestions');
      await until(() => view.eval('/QA one/.test(suggestList.children[1].textContent)'), 'open tab first');
      await rux.shell.call('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
      await rux.shell.call('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
      await until(() => view.eval('suggestList.children[1].getAttribute("aria-selected")==="true"'), 'selected');
      await rux.shell.call('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' });
      await rux.wait((t, s) => t.title === 'QA one' && s.tabs.items.length === 2, 'the open tab instead of a copy');
      await until(async () => await view.eval('document.visibilityState') === 'hidden', 'list closed');

      const width = await js('innerWidth');
      await rux.shell.click('#maximize');
      await until(async () => (await rux.state()).maximized && await js('innerWidth') > width, 'maximized');
      await rux.shell.click('#maximize');
      await until(async () => !(await rux.state()).maximized && await js('innerWidth') === width, 'restored');
      const { id } = await target();
      view.call('Page.crash').catch(() => {});
      await until(async () => { const next = await target(); return next && next.id !== id; }, 'a new popup view');
      await sleep(300);
      await rux.shell.click('#menu');
      await until(async () => (await rux.state()).menu, 'menu after a crash');
      const again = await popup();
      await until(() => again.eval('menuList.children.length>5'), 'drawn again');
      await again.click('[data-op=window]');
      await until(() => rux.exit === 0, 'exit from the menu');
    }),
    scenario('reload right after the start does not leave an empty tab', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      for (let i = 0; i < 2; i++) {
        await rux.restart();
        await rux.send('reload');
        await until(async () => (await rux.targets('Web')).some(t => t.url === web.url + '/one'), 'the page is opened');
      }
    }),
    scenario('own photo, own color and the new tab layout', async rux => {
      const js = code => rux.shell.eval(code), options = async () => (await rux.state()).options;
      const color = name => js(`document.documentElement.style.getPropertyValue('--${name}')`);
      await rux.shell.click('#customize');
      // A 16x16 red picture without compression.
      const picture = Buffer.alloc(54 + 768);
      picture.write('BM'); picture.writeUInt32LE(picture.length, 2); picture.writeUInt32LE(54, 10); picture.writeUInt32LE(40, 14);
      picture.writeInt32LE(16, 18); picture.writeInt32LE(16, 22); picture.writeUInt16LE(1, 26); picture.writeUInt16LE(24, 28);
      for (let i = 54; i < picture.length; i += 3) picture.set([20, 30, 160], i);
      const good = join(rux.dir, 'моё фото.bmp'), bad = join(rux.dir, 'bad.png');
      writeFileSync(good, picture); writeFileSync(bad, 'not a picture');
      await rux.shell.click('#photoPick');
      await rux.choose(bad);
      await until(() => js('photoStatus.textContent!==""'), 'refused');
      assert.equal((await options()).photo, 0);
      await rux.shell.click('#photoPick');
      await rux.choose(good);
      await until(async () => (await options()).palette, 'colors from the photo');
      assert.equal((await options()).backdrop, 'own');
      assert.equal(await js('photoStatus.textContent'), '');
      assert.equal(await js('document.querySelector("#scene img").naturalWidth'), 16);
      const accent = await color('accent');
      assert.equal(accent, (await options()).palette.accent);

      const set = async (key, value) => {
        await js(`(()=>{const n=document.querySelector('#lookPanel [data-option=${key}]');if(n.type==='checkbox')n.checked=${JSON.stringify(value)};else n.value=${JSON.stringify(value)};n.dispatchEvent(new Event('change'))})()`);
        await until(async () => (await options())[key] === value, key);
      };
      const width = () => js('document.querySelector(".start").offsetWidth');
      await set('dim', 40); await set('blur', 10); await set('searchWidth', 520); await set('tiles', 'large');
      await set('clock', 'center'); await set('seconds', true); await set('logo', false); await set('place', 'low'); await set('tabs', 'pill');
      assert.equal(await width(), 520);
      assert.equal(await js('document.querySelector(".tile").offsetWidth'), 70);
      assert.equal(await js('document.querySelector(".brand").offsetWidth'), 0);
      assert.match(await js('clockTime.textContent'), /:\d\d:\d\d/);
      await set('left', true); await set('sideWidth', 300);
      assert.equal(await js('document.querySelector(".strip").offsetWidth'), 300);
      await set('left', false);

      const names = async () => (await options()).links.map(link => link.name), before = await names();
      await js(`(()=>{const [a,b]=document.querySelectorAll('.link'),d=new DataTransfer(),go=(n,t)=>n.dispatchEvent(new DragEvent(t,{dataTransfer:d,bubbles:true,cancelable:true}));go(a,'dragstart');go(b,'dragover');go(b,'drop')})()`);
      await until(async () => (await names())[0] === before[1], 'tile moved');

      await rux.restart();
      await until(() => js('document.querySelector("#scene img")?.naturalWidth===16'), 'photo after a restart');
      assert.equal(await color('accent'), accent);
      await rux.shell.click('#customize');
      await js(`tintColor.value='#00aa88';tintColor.dispatchEvent(new Event('change'))`);
      await until(async () => (await rux.state()).prefs.colors, 'own color');
      await rux.shell.click('#tintLight');
      await until(() => js('document.documentElement.style.colorScheme==="light"'), 'light set');
      await set('daily', true);
      await until(() => js('!!document.querySelector("#scene svg")'), 'wallpaper of the day');
      await rux.shell.click('#photoDrop');
      await until(async () => (await options()).photo === 0, 'photo deleted');
      assert.ok(!readdirSync(rux.data).some(name => name.startsWith('wallpaper')));
    }),
    scenario('a video and an animated picture live on the new tab', async (rux, web) => {
      const js = code => rux.shell.eval(code), options = async () => (await rux.state()).options;
      const set = async (key, value) => {
        await js(`(()=>{const n=document.querySelector('#lookPanel [data-option=${key}]');if(n.type==='checkbox')n.checked=${JSON.stringify(value)};else n.value=${JSON.stringify(value)};n.dispatchEvent(new Event('change'))})()`);
        await until(async () => (await options())[key] === value, key);
      };
      const shown = key => js(`!document.querySelector('#lookPanel [data-option=${key}]').closest('label').hidden`);
      const style = name => js(`getComputedStyle(document.querySelector('#scene > *')).${name}`);
      // Two seconds of a green square, recorded by the page itself.
      await rux.open(web.url + '/one', 'QA one');
      const page = await rux.page(web.url + '/one');
      await page.eval(`(()=>{const c=document.createElement('canvas');c.width=160;c.height=90;const x=c.getContext('2d'),r=new MediaRecorder(c.captureStream(20),{mimeType:'video/webm'}),parts=[];
        let n=0;const t=setInterval(()=>{x.fillStyle='rgb(20,'+(120+n%40)+',60)';x.fillRect(0,0,160,90);n++},50);
        r.ondataavailable=e=>parts.push(e.data);r.onstop=async()=>{clearInterval(t);const b=new Uint8Array(await new Blob(parts).arrayBuffer());window.result=btoa(String.fromCharCode(...b))};
        r.start();setTimeout(()=>r.stop(),2000)})()`);
      const file = join(rux.dir, 'моё видео.webm'), gif = join(rux.dir, 'кот.gif'), bad = join(rux.dir, 'плохое.webm');
      writeFileSync(file, Buffer.from(await until(() => page.eval('window.result'), 'recorded'), 'base64'));
      // Two frames: red, then blue.
      writeFileSync(gif, Buffer.from('47494638396101000100800000ff00000000ff21ff0b4e45545343415045322e30030100000021f904000a0000002c00000000010001000002024401003b'.replace('02024401003b', '0202440100' + '21f904000a0000002c000000000100010000' + '02024c01003b'), 'hex'));
      writeFileSync(bad, Buffer.concat([Buffer.from('1a45dfa3', 'hex'), Buffer.alloc(200)]));
      await rux.send('closeActive');
      await until(() => js('!home.hidden'), 'start page');
      await rux.shell.click('#customize');
      assert.equal(await shown('closer'), false, 'no framing for a drawn wallpaper');

      await rux.shell.click('#photoPick');
      await rux.choose(file);
      const video = code => js(`(v=>${code})(document.querySelector('#scene video'))`);
      await until(() => video('v&&!v.paused&&v.videoWidth===160'), 'playing');
      await until(async () => (await options()).palette, 'colors from the video');
      assert.equal((await options()).media, 'video');
      assert.ok(await shown('closer') && await shown('speed') && await shown('motion'));
      // The second round needs the beginning of the file again.
      await js(`window.rounds=0;document.querySelector('#scene video').addEventListener('seeked',()=>rounds++);void 0`);
      await until(() => js('rounds>0'), 'played again from the start');

      await set('closer', 200); await set('flip', true); await set('focusX', 10); await set('filter', 'mono'); await set('bright', 80); await set('fit', 'contain'); await set('speed', 50);
      assert.equal(await style('transform'), 'matrix(-2, 0, 0, 2, 0, 0)');
      assert.equal(await style('filter'), 'brightness(0.8) grayscale(1)');
      assert.equal(await style('objectFit'), 'contain');
      assert.equal(await video('v.playbackRate'), .5);
      await set('motion', false);
      await until(() => video('v.paused'), 'paused');
      await set('motion', true);
      await until(() => video('!v.paused'), 'plays again');
      await rux.send('window', { action: 'minimize' });
      await until(() => video('v.paused'), 'rests in a minimized window');
      await rux.show();
      await until(() => video('!v.paused'), 'back with the window');
      await rux.open(web.url + '/two', 'QA two');
      await until(() => video('v.paused'), 'rests behind a site');
      await rux.send('closeActive');
      await until(() => video('!v.paused'), 'back on the start page');

      await rux.restart();
      await until(() => video('v&&!v.paused&&v.playbackRate===.5'), 'after a restart');
      await rux.shell.click('#customize');
      await rux.shell.click('#photoPick');
      await rux.choose(bad);
      await until(() => js('photoStatus.textContent!==""'), 'a damaged video is reported');

      await rux.shell.click('#photoPick');
      await rux.choose(gif);
      await until(() => js('document.querySelector("#scene img")?.naturalWidth===1'), 'animated picture');
      assert.deepEqual([(await options()).media, (await options()).closer], ['moving', 100], 'the framing starts over');
      assert.equal(await shown('speed'), false);
      await set('motion', false);
      await until(() => js('!!document.querySelector("#scene canvas")'), 'first frame stays');
      await rux.shell.click('#photoDrop');
      await until(() => js('!!document.querySelector("#scene svg")'), 'deleted');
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
      assert.equal(await js('getComputedStyle(split).display'), 'none');
      await set('part-split', true);
      await option('shown', ['split', 'bookmark', 'translate']);
      await set('opt-title', 'Мой старт');
      await option('title', 'Мой старт');
      await js(`linkList.value='Два | ${web.url}/two\\nплохо | file:///C:/a'`);
      await rux.shell.click('#saveLinks');
      assert.match(await js('linkStatus.textContent'), / 2$/);
      assert.equal((await rux.state()).options.links.length, 5);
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
      await until(async () => { const [w, h] = (await inner()).split(',').map(Number); return Math.abs(width - w - 240) < 2 && Math.abs(h - height - 40) < 40; }, 'page beside the tab column');
      assert.notEqual(await js('getComputedStyle(split).display'), 'none');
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
      assert.deepEqual(await js('[startTitle.textContent,links.children.length]'), ['Мой старт', 2]);
      await rux.shell.click('#links button');
      await rux.wait(t => t.title === 'QA two', 'quick link');
    }),

    scenario('a login window keeps its opener, answers it and closes itself', async (rux, web) => {
      const tabs = async () => (await rux.state()).tabs.items.length;
      await rux.open(web.url + '/one', 'QA one');
      const page = await rux.page(web.url + '/one');
      await page.eval(`window.answers=[];onmessage=e=>answers.push(e.data);void 0`);
      assert.equal(await page.eval(`!!(window.login=open('/two','login','width=500,height=600'))`, true), true);
      await rux.wait(t => t.url === web.url + '/two' && t.title === 'QA two', 'login tab');
      const login = await rux.page(web.url + '/two');
      assert.equal(await login.eval('!!opener'), true);
      await login.eval(`opener.postMessage('signed in',location.origin);setTimeout(close,300);void 0`);
      await rux.wait(t => t.url === web.url + '/one', 'back to the site');
      assert.equal(await tabs(), 1);
      assert.deepEqual(await page.eval('answers'), ['signed in']);
      assert.equal(await page.eval('login.closed'), true);

      // Many sites open an empty window first and send it to the address later.
      await page.eval(`window.login=open('about:blank','login');login.document.title='fake';void 0`, true);
      await until(async () => await tabs() === 2, 'empty window');
      assert.equal(await rux.shell.eval('address.value'), '', 'an empty window shows no address');
      await rux.send('reload');
      await page.eval(`login.location='/two';void 0`);
      await rux.wait(t => t.url === web.url + '/two' && t.title === 'QA two', 'sent to the address');
      await page.eval(`login.location='about:blank';void 0`);
      await rux.wait(t => t.url === '', 'the old address is gone with its page');
      await page.eval(`login.close()`);
      await rux.wait(t => t.url === web.url + '/one', 'closed by the site');
      await page.eval('close()');
      await sleep(500);
      assert.equal(await tabs(), 1, 'a usual tab does not close itself');
    }),

    scenario('sites ask for rights and the answers are kept', async (rux, web) => {
      const js = code => rux.shell.eval(code);
      const shown = () => js('question.hidden?null:questionSite.textContent+" "+questionText.textContent');
      const asked = text => until(async () => new RegExp(text).test(await shown()), 'question ' + text);
      const quiet = () => until(async () => await shown() === null, 'no question');
      const press = async id => { await until(() => js(`!${id}.disabled`), id); await rux.shell.click('#' + id); await quiet(); };
      const answer = () => until(() => page.eval('window.result'), 'answer to the page');
      const media = what => page.eval(`window.result=null;navigator.mediaDevices.getUserMedia(${JSON.stringify(what)}).then(()=>result='ok',e=>result=e.name);void 0`, true);
      const status = name => page.eval(`navigator.permissions.query({name:'${name}'}).then(s=>s.state)`);
      const settings = async () => { await rux.send('settings'); await until(() => js('!!document.querySelector("#rights p")'), 'list'); };
      // A refusal remembered by an older Rux, which the user never saw.
      await rux.close();
      const file = join(rux.data, 'Web/EBWebView/Default/Preferences'), kept = JSON.parse(readFileSync(file, 'utf8'));
      rmSync(join(rux.data, 'permissions-1'), { force: true });
      ((kept.profile ??= {}).content_settings ??= {}).exceptions = { ...kept.profile.content_settings.exceptions, media_stream_mic: { [web.url + ',*']: { setting: 2 } } };
      writeFileSync(file, JSON.stringify(kept));
      await rux.start();
      await rux.open(web.url + '/one', 'QA one');
      let page = await rux.page(web.url + '/one');
      await until(async () => await status('microphone') === 'prompt', 'old refusal dropped');

      assert.equal(await page.eval('Notification.requestPermission()'), 'denied', 'no question without a click');
      assert.equal(await status('notifications'), 'prompt');
      assert.equal(await shown(), null);

      const full = await page.eval('innerHeight');
      await media({ audio: true });
      await asked('127.0.0.1.*к микрофону$');
      assert.ok(await page.eval('innerHeight') < full, 'the question is above the page');
      assert.equal(await js('document.querySelector("header").getBoundingClientRect().height'), await js('innerHeight'), 'the question is fully visible');
      await press('permitLater');
      assert.equal(await answer(), 'NotAllowedError');
      assert.equal(await status('microphone'), 'prompt', 'closing is not a refusal for good');
      await until(async () => await page.eval('innerHeight') === full, 'full height again');

      await media({ audio: true, video: true });
      for (let i = 0; i < 2 && !await page.eval('window.result'); i++) {
        await until(async () => await shown() || await page.eval('window.result'), 'camera and microphone');
        if (await shown()) { await until(() => js('!permitAllow.disabled'), 'ready'); await rux.shell.click('#permitAllow'); await sleep(400); }
      }
      assert.equal(await answer(), 'ok');
      await media({ audio: true });
      assert.equal(await answer(), 'ok', 'allowed without a question');
      assert.equal(await shown(), null);

      await page.eval(`window.result=null;Notification.requestPermission().then(r=>result=r);void 0`, true);
      await asked('к показу уведомлений');
      await press('permitDeny');
      assert.equal(await answer(), 'denied');
      assert.equal(await status('notifications'), 'denied');

      // The question goes away together with the page or the tab.
      await page.eval(`navigator.geolocation.getCurrentPosition(()=>{},()=>{});void 0`, true);
      await asked('местоположению');
      await rux.send('downloads');
      await quiet();
      await rux.send('dismiss');
      await asked('местоположению');
      await rux.openNew(web.url + '/two', 'QA two');
      await quiet();
      await rux.send('closeActive');
      await asked('местоположению');
      await rux.open(web.url + '/two', 'QA two');
      await quiet();

      await rux.restart();
      await rux.wait(t => t.title === 'QA two', 'restored');
      page = await rux.page(web.url + '/two');
      await media({ audio: true });
      assert.equal(await answer(), 'ok', 'remembered after a restart');
      await settings();
      const list = () => js('[...document.querySelectorAll("#rights .right")].map(r=>[r.querySelector("small").textContent,r.querySelector("input").checked].join())');
      await until(async () => (await list()).join('|') === 'Микрофон,true|Камера,true|Уведомления,false', 'list of answers');
      await rux.shell.click('#rights .right input');
      await until(async () => (await list())[0] === 'Микрофон,false', 'forbidden in the settings');
      assert.equal(await status('microphone'), 'denied');
      await rux.shell.click('#rights .right .icon');
      await until(async () => (await list()).join('|') === 'Камера,true|Уведомления,false', 'forgotten');
      assert.equal(await status('microphone'), 'prompt');
    }),
    scenario('a page that leads to another one is not a network failure', async (rux, web) => {
      await rux.open(web.url + '/one', 'QA one');
      await rux.shell.eval(`window.__errors=[];const draw2=window.render;window.render=s=>{for(const t of s.tabs.items)if(t.error)__errors.push(t.error);draw2(s)};void 0`);
      await rux.send('navigate', { value: web.url + '/hop' });
      await rux.wait(t => t.title === 'QA two' && !t.loading, 'the second page');
      for (const path of ['/three', '/four', '/five']) await rux.send('navigate', { value: web.url + path });
      await rux.wait(t => t.title === 'QA five' && !t.loading, 'the last page');
      assert.deepEqual(await rux.shell.eval('__errors'), []);
    }),

    scenario('advertising is blocked, counted and allowed on a chosen site', async (rux, web) => {
      const js = code => rux.shell.eval(code), one = web.url + '/one';
      const count = () => js('shield.hidden?null:shieldCount.textContent');
      const load = page => page.eval(`Promise.all([fetch('/qa-ad.json').then(r=>r.status),new Promise(d=>{const s=document.createElement('script');s.src='/qa-ad.js';s.onload=()=>d('loaded');s.onerror=()=>d('failed');document.head.append(s)}),fetch('/plain').then(r=>r.status)])`);
      const looks = page => page.eval(`[...document.querySelectorAll('[data-test]')].map(e=>getComputedStyle(e).display).join()`);
      await rux.open(one, 'QA one');
      const hits = () => [...web.hits.keys()].filter(path => path.includes('qa-ad')).length;
      assert.equal(await count(), '', 'nothing blocked yet');
      let page = await rux.page(one);
      assert.deepEqual(await load(page), [403, 'failed', 200]);
      assert.equal(hits(), 0, 'nothing reached the server');
      await until(async () => await count() === '2', 'two blocked');

      // An advertising window opened by a click.
      await page.eval(`window.open('/qa-popup');void 0`, true);
      await until(async () => await count() === '3', 'window blocked');
      assert.equal((await rux.state()).tabs.items.length, 1);

      await rux.open(web.url + '/ads', 'QA ads');
      page = await rux.page(web.url + '/ads');
      await until(async () => await looks(page) === 'none,none,block', 'empty places are hidden');
      assert.equal(await count(), '', 'a new page starts from zero');

      const height = await page.eval('innerHeight');
      await rux.shell.click('#shield');
      await until(async () => await page.eval('innerHeight') === height - 52, 'the line moves the page');
      assert.equal(await js('shieldSite.textContent'), '127.0.0.1');
      await rux.shell.click('#shieldSwitch');
      await until(async () => await looks(page) === 'block,block,block', 'shown on the chosen site');
      assert.deepEqual(await load(page), [200, 'loaded', 200]);
      assert.deepEqual((await rux.state()).options.unblocked, ['127.0.0.1']);
      await rux.restart();
      await rux.wait(t => t.title === 'QA ads', 'restored');
      page = await rux.page(web.url + '/ads');
      assert.deepEqual(await load(page), [200, 'loaded', 200], 'the exception is remembered');
      await rux.shell.click('#shield');
      await rux.shell.click('#shieldSwitch');
      await until(async () => await looks(page) === 'none,none,block', 'blocked again');

      await rux.shell.click('#shieldAll');
      await until(async () => await looks(page) === 'block,block,block', 'off everywhere from the line');
      assert.ok(await js('shieldSwitch.hidden'));
      await rux.shell.click('#shieldAll');
      await until(async () => await looks(page) === 'none,none,block', 'on again');

      await rux.send('settings');
      await until(() => js('/обновлены/.test(listState?.textContent)'), 'date of the lists');
      await rux.shell.click('#opt-blocking');
      await until(async () => (await rux.state()).options.blocking === false, 'turned off');
      await rux.send('dismiss');
      await rux.send('reload');
      await until(async () => await looks(page) === 'block,block,block', 'off everywhere');
      assert.ok(await js('!shield.hidden'), 'the shield stays to turn it on again');
    }),
    // Next scenario
  ]);
});
