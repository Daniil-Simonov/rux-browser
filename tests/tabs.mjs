import test from 'node:test';
import assert from 'node:assert/strict';
import { renderTabs } from '../ui/tabs.js';

// Only the DOM operations used by the group editor, without a WebView or network.
class Element {
  children = [];
  dataset = {};
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children = nodes; }
  setAttribute(name, value) { this[name] = value; }
  querySelector() { return null; }
  get firstChild() { return this.children[0]; }
  classList = { toggle() {} };
  focus() {}
}

test('Ungroup sends only the selected group id and never closes a tab', () => {
  globalThis.document = {
    createElement: () => new Element(), createElementNS: () => new Element(),
    createDocumentFragment: () => new Element(),
  };
  globalThis.Option = class {};
  const elements = new Map(), messages = [];
  const byId = id => {
    if (!elements.has(id)) elements.set(id, new Element());
    return elements.get(id);
  };
  const groups = [3,7].map(id => ({id, color:'blue', name:'Group '+id, collapsed:false}));
  const items = groups.map(g => ({id:g.id+1, group:g.id, title:'Tab'}));
  renderTabs({tabs:{groups,items,active:4},groupsOpen:true,language:'ru',
    byId,l:{},label(){},send:(op,args)=>messages.push({op,...args})});
  const row = byId('groupList').children[1];
  row.children.find(button => button.textContent==='Разгруппировать').onclick();
  assert.deepEqual(messages,[{op:'group',action:{kind:'remove',id:7}}]);
});
