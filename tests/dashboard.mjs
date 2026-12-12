import test from 'node:test';
import assert from 'node:assert/strict';
import { changeWidgets } from '../ui/widgets.js';
import { tabRows } from '../ui/dashboard.js';

test('Widget order, removal, bounds and adding back',()=>{
  const base=['clock','note'];
  assert.deepEqual(changeWidgets(base,'clock',1),['note','clock']);
  assert.deepEqual(changeWidgets(base,'clock',-1),base);
  assert.deepEqual(changeWidgets(base,'unknown',0),base);
  const hidden=changeWidgets(base,'note',0);
  assert.deepEqual(hidden,['clock']);
  assert.deepEqual(changeWidgets(hidden,'note',0),base);
});

test('Dashboard retains order, pinned and collapsed tabs without exposing extra fields', () => {
  const tabs = {active:11, groups:[{id:2,name:'Work',collapsed:true}], items:[
    {id:8,pinned:true,title:'Pinned',url:'https://example.org/'},
    {id:9,group:2,url:'https://b.example/'}, {id:11}
  ]};
  assert.deepEqual(tabRows(tabs,{new:'New',pinned:'Pin'}),[
    {id:8,active:false,title:'Pinned',note:'Pin'},
    {id:9,active:false,title:'https://b.example/',note:'Work'},
    {id:11,active:true,title:'New',note:''}
  ]);
});
