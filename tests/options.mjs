import test from 'node:test';
import assert from 'node:assert/strict';
import { parseLinks, presets } from '../ui/options.js';
import { parseTheme } from '../ui/themes.js';

test('quick links accept names and addresses and point at the wrong line', () => {
  assert.deepEqual(parseLinks('Почта | mail.example.org\n\nhttps://www.example.org/a|b'), { links: [
    { name: 'Почта', url: 'https://mail.example.org/' }, { name: 'https://www.example.org/a', url: 'https://b/' }] });
  assert.deepEqual(parseLinks('example.org'), { links: [{ name: 'example.org', url: 'https://example.org/' }] });
  assert.deepEqual(parseLinks('a | example.org\nb | file:///C:/a'), { bad: 2 });
  assert.deepEqual(parseLinks('a | https://user:pass@example.org'), { bad: 1 });
  assert.deepEqual(parseLinks('javascript:alert(1)'), { bad: 1 });
  assert.deepEqual(parseLinks(Array(13).fill('example.org').join('\n')), { bad: 13 });
  assert.deepEqual(parseLinks(' '), { links: [] });
});

test('every color set is a valid theme', () => {
  for (const [accent, background, panel] of Object.values(presets)) assert.ok(parseTheme(JSON.stringify({ accent, background, panel })));
});
