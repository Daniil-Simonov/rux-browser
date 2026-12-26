import test from 'node:test';
import assert from 'node:assert/strict';
import { readable } from '../ui/icons.js';
import { scenes } from '../ui/scenes.js';
import { isAddress, suggestions } from '../ui/suggest.js';
import { storeItem } from '../ui/extensions.js';
import { colorsOf, contrast } from '../ui/themes.js';

test('Every wallpaper is drawn with finite numbers and its colors stay readable', () => {
  for (const [name, { draw, colors }] of Object.entries(scenes)) {
    const text = JSON.stringify(draw());
    assert.doesNotMatch(text, /NaN|Infinity|undefined|null/, name);
    assert.ok(text.length < 200000, name);
    const [accent, background, panel] = colors;
    for (const color of [background, panel]) {
      assert.ok(Math.max(contrast(color, '#14171b'), contrast(color, '#f5f7fa')) > 7, name + ' text');
      assert.ok(contrast(accent, color) > (scenes[name].light ? 2 : 4.5), name + ' accent');
    }
  }
});

test('Window colors follow the wallpaper only with the system theme and without own colors', () => {
  const options = { tint: true, backdrop: 'dusk' }, colors = { accent: '#111111', background: '#222222', panel: '#333333' };
  assert.equal(colorsOf({ theme: 'system', colors: null }, options).accent, scenes.dusk.colors[0]);
  assert.equal(colorsOf({ theme: 'system', colors }, options), colors);
  for (const [prefs, next] of [[{ theme: 'dark' }, options], [{ theme: 'system' }, { ...options, tint: false }], [{ theme: 'system' }, { ...options, backdrop: 'plain' }]])
    assert.equal(colorsOf(prefs, next), null);
});

test('Addresses are readable but never hide spaces or invisible characters', () => {
  assert.equal(readable('https://a.org/%D0%AF%D0%B7%D1%8B%D0%BA?q=%20x'), 'https://a.org/Язык?q=%20x');
  for (const kept of ['https://a.org/%E2%80%AEgro', 'https://a.org/%C2%A0', 'https://a.org/%D0', 'https://a.org/%2Fb'])
    assert.equal(readable(kept), kept);
});

test('Suggestions start with what Enter does and never repeat an address', () => {
  for (const yes of ['a.org', 'a.org/x y'.slice(0, 7), 'localhost:80', '127.0.0.1:5/x', 'https://a', 'пример.рф']) assert.ok(isAddress(yes), yes);
  for (const no of ['rust', 'что такое a.org', '3 . 5', 'a@b.c']) assert.ok(!isAddress(no), no);
  const state = { tabs: [{ id: 1, title: 'Rust', url: 'https://r.org/' }, { id: 2, title: 'Rust two', url: 'https://two.org/' }], active: 1, engine: 'Bing', language: 'en' };
  const found = [{ list: 'history', url: 'https://two.org/', title: 'Rust two' }, { list: 'history', url: 'https://h.org/', title: '' }, { list: 'bookmarks', url: 'https://h.org/', title: 'Mark' }];
  const rows = suggestions({ query: ' rust ', found, ...state });
  assert.deepEqual(rows.map(r => [r.kind, r.title]), [['search', 'rust'], ['tab', 'Rust two'], ['bookmarks', 'Mark']]);
  assert.equal(rows[1].tab, 2);
  assert.deepEqual(suggestions({ query: '  ', found, ...state }), []);
});

test('Only the page of one extension in a store can be installed from the toolbar', () => {
  const id = 'abcdefghijklmnopabcdefghijklmnop';
  assert.equal(storeItem(`https://chromewebstore.google.com/detail/name/${id}?hl=ru`), `https://chromewebstore.google.com/detail/name/${id}`);
  assert.ok(storeItem(`https://microsoftedge.microsoft.com/addons/detail/name/${id}`));
  for (const no of ['', 'https://chromewebstore.google.com/category/extensions', `https://example.org/detail/${id}`, `https://chromewebstore.google.com.evil.org/detail/${id}`]) assert.equal(storeItem(no), null);
});
