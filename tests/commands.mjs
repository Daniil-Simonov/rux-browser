import test from 'node:test';
import assert from 'node:assert/strict';
import {commandList, matches, selectionIndex, renderCommands, addressAction} from '../ui/commands.js';

const tabs = {active:1,groups:[{id:2,name:'Книги'}],items:[
  {id:1,title:'Current'}, {id:4,group:2,title:'<script>closeActive()</script>',url:'https://example.org/'}
]};
const labels = {new:'Новая вкладка',history:'История',bookmarks:'Закладки',settings:'Настройки',downloads:'Загрузки'};
const list = commandList(tabs,labels,'ru');

test('Matches localized actions and ignores empty terms', () => {
  assert.equal(matches(list,'  ИСТор ').at(0).args.list,'history');
  assert.equal(matches(list,'rux THEMES').at(0).op,'settings');
  assert.equal(matches(list,'Current').length,0);
  assert.deepEqual(matches(list,'  '),list);
  assert.equal(matches(list,'javascript:').length,0);
});

test('A matching page title can only select the original tab', () => {
  const found = matches(list,'книги   Example.ORG closeactive');
  assert.equal(found.length,1);
  assert.equal(found[0].op,'select');
  assert.deepEqual(found[0].args,{id:4});
  assert.equal(matches(commandList(tabs,labels,'en'),'tab groups')[0].op,'groups');
});

test('Background title updates retain the action by kind, collection or tab ID', () => {
  const page = list.find(r=>r.op==='select');
  const history = list.find(r=>r.args?.list==='history');
  const changed = [{...page,title:'Updated'}, ...list.filter(r=>r!==page)];
  assert.equal(selectionIndex(changed,page),0);
  assert.equal(changed[selectionIndex(changed,history)].args.list,'history');
  assert.equal(selectionIndex(changed.slice(1),page),-1);
  assert.equal(selectionIndex([],null),-1);
});

test('Keyboard selection survives background changes and cannot jump to a different match', () => {
  class Element {
    hidden = true;
    dataset = {};
    value = '';
    children = [];
    setAttribute(k,v) {this[k]=v;}
    removeAttribute(k) {delete this[k];}
    append(...children) {this.children.push(...children);}
    replaceChildren(...children) {this.children=children;}
    focus() {}
    scrollIntoView() {}
  }
  globalThis.window = {};
  globalThis.document = {createElement:()=>new Element(),createElementNS:()=>new Element()};
  const elements={}, calls=[];
  const byId=id=>elements[id]??=new Element();
  const render=items=>renderCommands({open:true,language:'ru',tabs:{...tabs,items},l:labels,byId,
    send:(...args)=>calls.push(args),label(){}});
  const input=byId('commandQuery');
  const key=key=>input.onkeydown({key,preventDefault(){}});
  const pages=[{id:2,title:'Match A'},{id:3,title:'Match B'}];
  render(pages);
  input.value='match';
  input.oninput();
  key('ArrowDown');
  render([{id:2,title:'Changed'},pages[1]]);
  key('Enter');
  assert.deepEqual(calls,[['select',{id:3}]]);
  render([pages[0]]);
  render([{id:2,title:'Match again'}]);
  key('Enter');
  assert.equal(calls.length,1);
  key('ArrowDown');
  key('Enter');
  assert.deepEqual(calls.at(-1),['select',{id:2}]);
  window.libraryMatches({query:'other',rows:[]});
  renderCommands({open:false,byId,send(){},label(){},language:'ru'});
});

test('Local fuzzy matches, identity of themes and explicit site navigation',()=>{
  assert.equal(matches(list,'истря')[0].args.list,'history');
  const ocean=list.find(item=>item.args?.theme==='ocean');
  assert.equal(selectionIndex(list,ocean),list.indexOf(ocean));
  assert.equal(addressAction('example.org','en').args.value,'https://example.org/');
  for (const unsafe of ['javascript:alert(1)','file:///C:/test','powershell','https://a:b@example.org','two words']) {
    assert.equal(addressAction(unsafe,'ru'),null);
  }
});
