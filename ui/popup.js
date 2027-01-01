// The main menu and address suggestions: a small view above the page.
import { holdWhilePressed } from './hold.js';
import { addSites, icon, siteIcon } from './icons.js';
import { colorsOf, paint } from './themes.js';
const send = (op, args = {}) => window.ipc.postMessage(JSON.stringify({op,...args}));
const byId = id => document.getElementById(id);
const words = {
 ru:{bookmarks:'Закладки',history:'История',downloads:'Загрузки',extensions:'Расширения',new:'Новая вкладка',reopen:'Вернуть закрытую вкладку',zoom:'Масштаб',zoomIn:'Увеличить',zoomOut:'Уменьшить',full:'Во весь экран',
  translate:'Перевести страницу',pip:'Видео поверх окон',pin:'Закрепить вкладку',unpin:'Открепить вкладку',split:'Разделить экран',groups:'Группы вкладок',spaces:'Рабочие пространства',palette:'Найти действие',theme:'Сменить тему',language:'English',settings:'Настройки',exit:'Выход'},
 en:{bookmarks:'Bookmarks',history:'History',downloads:'Downloads',extensions:'Extensions',new:'New tab',reopen:'Reopen closed tab',zoom:'Zoom',zoomIn:'Zoom in',zoomOut:'Zoom out',full:'Full screen',
  translate:'Translate page',pip:'Video above windows',pin:'Pin tab',unpin:'Unpin tab',split:'Split the screen',groups:'Tab groups',spaces:'Workspaces',palette:'Find an action',theme:'Change theme',language:'Русский',settings:'Settings',exit:'Exit'}
};

function element(parent, tag, props = {}, ...nodes) {
 const node = document.createElement(tag);
 Object.assign(node,props);
 node.append(...nodes);
 parent.append(node);
 return node;
}
function drawMenu({prefs,tabs,home}) {
 const w = words[prefs.language], tab = tabs.items.find(t => t.id === tabs.active), list = byId('menuList');
 list.replaceChildren();
 const tiles = element(list,'div',{className:'tiles'});
 for (const [name,picture,op,args] of [['bookmarks','star','library',{list:'bookmarks',page:0}],['history','history','library',{list:'history',page:0}],['downloads','download','downloads'],['extensions','puzzle','extensions']]) {
  element(tiles,'button',{onclick:() => send(op,args)},icon(picture),w[name]).setAttribute('role','menuitem');
 }
 const row = (name, picture, op, hint, args, disabled) => {
  const line = element(list,'button',{className:'row',disabled:!!disabled,onclick:() => send(op,args)},icon(picture),w[name]);
  line.dataset.op = op;
  line.setAttribute('role','menuitem');
  if (hint) element(line,'small',{textContent:hint});
 };
 row('new','plus','new','Ctrl+T');
 row('reopen','reopen','reopen','Ctrl+Shift+T');
 const zoom = element(list,'div',{className:'row zoom'},icon('search'));
 element(zoom,'span',{textContent:w.zoom});
 const step = (name, picture, op, args) => { const b = element(zoom,'button',{title:w[name],disabled:home,onclick:() => send(op,args)},icon(picture)); b.setAttribute('aria-label',w[name]); };
 step('zoomOut','minus','zoom',{step:-1});
 element(zoom,'output',{textContent:(tab.zoom || 100) + '%'});
 step('zoomIn','plus','zoom',{step:1});
 step('full','full','fullscreen');
 element(list,'hr');
 row('translate','translate','translate','',{},!tab.url);
 row('pip','pip','pip','Ctrl+Shift+X',{},!tab.url);
 row(tab.pinned ? 'unpin' : 'pin','pin','togglePin','Ctrl+Shift+P');
 row('split','split','splitPanel','Ctrl+Shift+S');
 row('groups','groups','groups','Ctrl+Shift+G');
 row('spaces','spaces','spaces','Ctrl+Shift+E');
 row('palette','command','palette','Ctrl+K');
 element(list,'hr');
 row('theme','theme','theme');
 row('language','language','language');
 row('settings','settings','settings');
 row('exit','exit','window','',{action:'close'});
 send('popupSize',{height:list.scrollHeight + 2});
}

let last, wasMenu = false;
const drawState = state => {
 last = state;
 const {prefs,options,menu} = state, html = document.documentElement;
 html.lang = prefs.language;
 html.dataset.theme = prefs.theme;
 html.dataset.font = options.font;
 html.style.setProperty('--radius',options.radius + 'px');
 paint(colorsOf(prefs,options));
 byId('menuList').hidden = !menu;
 byId('suggestList').hidden = menu;
 if (menu) drawMenu(state); else if (wasMenu) byId('menuList').replaceChildren();
 wasMenu = menu;
};
window.render = holdWhilePressed(drawState,document).render;
let shown = '';
window.suggest = ({rows,selected}) => {
 const list = byId('suggestList'), key = JSON.stringify(rows);
 byId('menuList').hidden = true;
 list.hidden = false;
 if (key !== shown) {
  shown = key;
  list.replaceChildren(...rows.map((row,index) => {
   const line = document.createElement('div');
   line.setAttribute('role','option');
   line.append(row.kind === 'search' ? icon('search') : row.kind === 'go' ? icon('globe') : siteIcon(row.url));
   element(line,'span',{textContent:row.title});
   element(line,'small',{textContent:row.detail});
   if (row.kind === 'bookmarks') line.append(icon('star',true));
   if (row.kind === 'tab') line.append(icon('forward'));
   // The press, not the release: the field loses its focus in between.
   line.onmousedown = e => { e.preventDefault(); send('pick',{index}); };
   return line;
  }));
 }
 [...list.children].forEach((line,index) => line.setAttribute('aria-selected',String(index === selected)));
};
window.addIcons = data => { addSites(data); shown = ''; };
window.onblur = () => { if (last?.menu) send('popupBlur'); };
window.onkeydown = e => {
 if (e.key === 'Escape') send('popupBlur');
 if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
 e.preventDefault();
 const rows = [...byId('menuList').querySelectorAll('button:enabled')], now = rows.indexOf(document.activeElement);
 rows[(now + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length]?.focus();
};
window.oncontextmenu = e => e.preventDefault();
send('ready');
