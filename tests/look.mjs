import test from 'node:test';
import assert from 'node:assert/strict';
import { readable } from '../ui/icons.js';
import { backdropOf, scenes } from '../ui/scenes.js';
import { isAddress, suggestions } from '../ui/suggest.js';
import { lens, moveItem } from '../ui/options.js';
import { storeItem } from '../ui/extensions.js';
import { colorsOf, contrast, isDark, paletteOf, scheme } from '../ui/themes.js';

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

test('One color of any kind gives a readable dark and light set', () => {
  for (const color of ['#000000', '#ffffff', '#ff0000', '#0000ff', '#ffff00', '#808080', '#123456', '#fefefe'])
    for (const dark of [true, false]) {
      const { accent, background, panel } = scheme(color, dark);
      for (const value of [accent, background, panel]) assert.match(value, /^#[0-9a-f]{6}$/);
      assert.equal(isDark(panel), dark, color);
      assert.ok(contrast(accent, panel) >= (dark ? 4.5 : 3), color + ' ' + dark);
    }
});

test('A picture gives its own hue, brightness and a calm set without color', () => {
  const fill = (...pixel) => new Uint8ClampedArray(Array.from({ length: 64 }, () => pixel).flat());
  const red = paletteOf(fill(150, 20, 20, 255)), [r, g, b] = red.accent.slice(1).match(/../g).map(v => parseInt(v, 16));
  assert.ok(r > g && r > b && isDark(red.panel));
  assert.ok(!isDark(paletteOf(fill(240, 240, 250, 255)).panel));
  for (const pixels of [fill(0, 0, 0, 255), fill(255, 0, 0, 0), new Uint8ClampedArray(0)])
    for (const value of Object.values(paletteOf(pixels))) assert.match(value, /^#[0-9a-f]{6}$/);
});

test('The daily wallpaper changes every day and a missing photo is not shown', () => {
  const names = Array.from({ length: 8 }, (_, i) => backdropOf({ daily: true, backdrop: 'plain' }, new Date(2026, 11, 28 + i, 0, 5)));
  assert.equal(new Set(names).size, Object.keys(scenes).length);
  assert.equal(backdropOf({ daily: true }, new Date(2026, 11, 28, 23, 55)), names[0]);
  assert.equal(backdropOf({ backdrop: 'own', photo: 0 }), 'plain');
  assert.equal(backdropOf({ backdrop: 'own', photo: 5 }), 'own');
  const palette = { accent: '#111111', background: '#222222', panel: '#333333' };
  assert.equal(colorsOf({ theme: 'system' }, { tint: true, backdrop: 'own', photo: 5, palette }), palette);
});

test('A dragged tile takes the place of the one under it', () => {
  assert.deepEqual([moveItem([1, 2, 3], 0, 2), moveItem([1, 2, 3], 2, 0), moveItem([1, 2, 3], 1, 1)], [[2, 3, 1], [3, 1, 2], [1, 2, 3]]);
});

test('Framing touches only the own wallpaper, filters work for any of them', () => {
  const look = { backdrop: 'own', blur: 0, bright: 100, vivid: 100, filter: 'none', closer: 150, flip: true, fit: 'contain', focusX: 20, focusY: 80 };
  assert.deepEqual(lens(look), { filter: 'none', transform: 'scale(-1.5,1.5)', fit: 'contain', point: '20% 80%' });
  assert.deepEqual(lens({ ...look, backdrop: 'dusk', blur: 4, vivid: 0, filter: 'mono' }), { filter: 'saturate(0) grayscale(1) blur(4px)', transform: 'scale(1.12,1.12)', fit: 'cover', point: '50% 50%' });
});
