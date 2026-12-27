import test from 'node:test';
import assert from 'node:assert/strict';
import { PAUSE, renderQuestion, renderRights, siteName } from '../ui/permissions.js';

class Element {
  children = [];
  dataset = {};
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children = nodes; }
  setAttribute(name, value) { this[name] = value; }
}
globalThis.document = { createElement: () => new Element(), createElementNS: () => new Element() };

function panel() {
  const elements = new Map(), messages = [];
  const byId = id => elements.get(id) ?? elements.set(id, new Element()).get(id);
  return { byId, messages, rest: { language: 'ru', byId, label() {}, send: (op, args) => messages.push({ op, ...args }) } };
}

test('A question names the site, ignores early clicks and answers only what was shown', async () => {
  const { byId, messages, rest } = panel();
  renderQuestion({ question: { origin: 'https://meet.example.org', kinds: ['microphone', 'camera'], ids: [4, 5] }, ...rest });
  assert.equal(byId('question').hidden, false);
  assert.equal(byId('questionSite').textContent, 'meet.example.org');
  assert.equal(byId('questionText').textContent, 'хочет получить доступ: к микрофону и к камере');
  assert.ok(byId('permitAllow').disabled && byId('permitDeny').disabled);
  await new Promise(done => setTimeout(done, PAUSE + 50));
  assert.ok(!byId('permitAllow').disabled);
  byId('permitAllow').onclick(); byId('permitDeny').onclick(); byId('permitLater').onclick();
  assert.deepEqual(messages.map(m => [m.op, m.ids, m.allow]), [['permit', [4, 5], true], ['permit', [4, 5], false], ['permit', [4, 5], null]]);
  // Another request joins: the buttons wait again.
  renderQuestion({ question: { origin: 'https://meet.example.org', kinds: ['camera'], ids: [6] }, ...rest });
  assert.ok(byId('permitAllow').disabled);
  renderQuestion({ question: null, ...rest });
  assert.equal(byId('question').hidden, true);
});

test('Remembered answers can be changed and forgotten', () => {
  const { byId, messages, rest } = panel();
  renderRights({ rights: [{ origin: 'http://a.org', kind: 'camera', allow: false }], ...rest });
  const [, box, forget] = byId('rights').children[1].children.slice(1);
  assert.equal(box.checked, false);
  box.checked = true; box.onchange(); forget.onclick();
  assert.deepEqual(messages.map(m => [m.op, m.origin, m.kind, m.allow]), [['setRight', 'http://a.org', 'camera', true], ['setRight', 'http://a.org', 'camera', null]]);
  assert.equal(siteName('http://a.org'), 'http://a.org', 'an unprotected address is noticeable');
});
