import test from 'node:test';
import assert from 'node:assert/strict';
import { badge, countBlocked, listText, renderLists, renderShield } from '../ui/guard.js';

class Element {
  children = [];
  dataset = {};
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children = nodes; }
  setAttribute(name, value) { this[name] = value; }
}
globalThis.document = { createElement: () => new Element(), createElementNS: () => new Element() };
const elements = new Map(), byId = id => elements.get(id) ?? elements.set(id, new Element()).get(id);

test('The shield counts, opens its line and switches one site', () => {
  const sent = [], rest = { language: 'ru', byId, label: (e, text) => { e.title = text; }, send: op => sent.push(op) };
  renderShield({ shield: null, ...rest });
  assert.ok(byId('shield').hidden && byId('shieldLine').hidden);
  countBlocked(5);
  assert.ok(byId('shield').hidden, 'a late number does not bring the shield back');
  renderShield({ shield: { site: 'news.example', off: false, count: 0, open: false }, ...rest });
  assert.ok(!byId('shield').hidden && byId('shieldLine').hidden);
  assert.equal(byId('shieldCount').textContent, '');
  countBlocked(7);
  assert.equal(byId('shieldCount').textContent, '7');
  renderShield({ shield: { site: 'news.example', off: true, count: 7, open: true }, ...rest });
  assert.equal(byId('shieldCount').textContent, '');
  assert.equal(byId('shieldSwitch').textContent, 'Включить на этом сайте');
  byId('shield').onclick(); byId('shieldSwitch').onclick(); byId('shieldClose').onclick(); byId('shieldAll').onclick();
  assert.deepEqual(sent, ['guard', 'guardSite', 'guard', 'guardAll']);
  renderShield({ shield: { site: 'news.example', off: false, all: true, count: 0, open: true }, ...rest });
  assert.ok(byId('shieldSwitch').hidden);
  assert.equal(byId('shieldAll').textContent, 'Включить блокировку');
  assert.deepEqual([0, 12, 1000].map(badge), ['', '12', '999+']);
});

test('The settings say plainly when ads are not blocked and list the exceptions', () => {
  assert.match(listText({ busy: false, failed: true, updated: 0 }, 'ru'), /не блокируется.*ещё раз/);
  assert.match(listText({ busy: false, failed: false, updated: 1798800000 }, 'ru'), /обновлены .*202\d/);
  const saved = [];
  byId('listState');
  renderLists({ lists: { busy: false, failed: false, updated: 1 }, options: { blocking: true, unblocked: ['a.org', 'b.org'] }, language: 'ru', byId, save: change => saved.push(change) });
  byId('unblocked').children[0].children[1].onclick();
  assert.deepEqual(saved, [{ unblocked: ['b.org'] }]);
});
