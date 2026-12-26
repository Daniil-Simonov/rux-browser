import test from 'node:test';
import assert from 'node:assert/strict';
import { renderSpaces } from '../ui/spaces.js';
import { renderSplit } from '../ui/split.js';
import { renderTabs } from '../ui/tabs.js';

// Only the DOM operations used by the three editors. A select drops its value with its options.
class Element {
  children = [];
  dataset = {};
  value = '';
  classList = { toggle() {} };
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children = nodes; this.value = nodes[0]?.value ?? ''; }
  setAttribute(name, value) { this[name] = value; }
  querySelector() { return null; }
  get firstChild() { return this.children[0]; }
  focus() {}
  select() {}
}
globalThis.document = { createElement: () => new Element(), createElementNS: () => new Element(), createDocumentFragment: () => new Element() };
globalThis.Option = class { constructor(text, value) { Object.assign(this, { text, value }); } };

function panel(render, state) {
  const elements = new Map(), messages = [];
  const byId = id => elements.get(id) ?? elements.set(id, new Element()).get(id);
  return {
    byId, messages,
    draw: changes => render({ ...Object.assign(state, changes), byId, l: { save: 'Save' }, label() {}, send: (op, args) => messages.push({ op, ...args }) }),
    input(id, value, event = 'onchange') { byId(id).value = value; byId(id)[event](); },
  };
}

test('A workspace edit survives a language change and ends with cancel, removal or closing', () => {
  const space = (id, name) => ({ id, count: 1, label: { name, icon: 'home', color: 'green' } });
  const tabs = { active: 1, items: [] };
  const ui = panel(renderSpaces, { open: true, language: 'ru', tabs, spaces: { current: 1, items: [space(1, 'Before'), space(2, 'Other')] } });
  const edit = i => ui.byId('spaceList').children[i].children[2].onclick();
  const fields = () => ['spaceName', 'spaceIcon', 'spaceColor'].map(id => ui.byId(id).value);
  ui.draw();
  edit(0);
  ui.input('spaceName', 'Unsaved', 'oninput');
  ui.input('spaceIcon', 'star');
  ui.input('spaceColor', 'rose');
  for (const language of ['en', 'ru']) {
    ui.draw({ language });
    assert.deepEqual(fields(), ['Unsaved', 'star', 'rose']);
  }
  edit(1);
  assert.deepEqual(fields(), ['Other', 'home', 'green']);
  ui.draw({ language: 'en' });
  assert.deepEqual(fields(), ['Other', 'home', 'green']);
  ui.input('spaceName', 'Lost', 'oninput');
  ui.draw({ spaces: { current: 1, items: [space(1, 'Before')] } });
  assert.equal(ui.byId('spaceName').value, '', 'the edited workspace was removed');
  edit(0);
  ui.input('spaceName', 'Saved', 'oninput');
  ui.byId('spaceForm').onsubmit({ preventDefault() {} });
  assert.deepEqual(ui.messages.at(-1).action, { kind: 'rename', id: 1, label: { name: 'Saved', color: 'green', icon: 'home' } });
  ui.input('spaceName', 'New', 'oninput');
  ui.draw({ language: 'ru' });
  assert.equal(ui.byId('spaceName').value, 'New');
  ui.draw({ open: false });
  ui.draw({ open: true });
  assert.equal(ui.byId('spaceName').value, '');
});

test('A split draft survives a language change but not a new layout or closing', () => {
  const items = [1, 2, 3].map(id => ({ id, url: 'https://example.org/' + id }));
  const ui = panel(renderSplit, { open: true, language: 'ru', tabs: { active: 1, split: null, items } });
  const row = i => { const [check, , weight] = ui.byId('paneList').children[i].children; return { check, weight }; };
  const view = () => [ui.byId('orientation').value, ...[0, 1, 2].map(i => row(i).check.checked && row(i).weight.value)];
  ui.draw();
  assert.deepEqual(view(), ['cols', '1', '1', false]);
  row(2).check.checked = true; row(2).check.onchange();
  row(0).weight.value = '3'; row(0).weight.onchange();
  ui.input('orientation', 'rows');
  for (const language of ['en', 'ru']) {
    ui.draw({ language });
    assert.deepEqual(view(), ['rows', '3', '1', '1']);
  }
  ui.byId('applySplit').onclick();
  assert.deepEqual(ui.messages.at(-1).split, { ids: [1, 2, 3], rows: true, weights: [3, 1, 1] });
  ui.draw({ tabs: { active: 1, items, split: { ids: [2, 3], rows: false, weights: [1, 2] } } });
  assert.deepEqual(view(), ['cols', false, '1', '2']);
  ui.input('orientation', 'rows');
  ui.draw({ open: false });
  ui.draw({ open: true });
  assert.equal(ui.byId('orientation').value, 'cols');
});

test('A group edit survives a language change and other updates', () => {
  const group = { id: 3, name: 'Before', color: 'blue', collapsed: false };
  const items = [{ id: 1, group: 3, title: 'Tab' }];
  const ui = panel(renderTabs, { groupsOpen: true, language: 'ru', tabs: { groups: [group], items, active: 1 } });
  ui.draw();
  ui.byId('groupList').children[0].children[1].onclick();
  ui.input('groupName', 'Unsaved', 'oninput');
  ui.input('groupColor', 'rose');
  ui.draw({ language: 'en' });
  assert.deepEqual([ui.byId('groupName').value, ui.byId('groupColor').value], ['Unsaved', 'rose']);
  ui.byId('groupReset').onclick();
  ui.draw({ language: 'ru' });
  assert.equal(ui.byId('groupName').value, '');
});
