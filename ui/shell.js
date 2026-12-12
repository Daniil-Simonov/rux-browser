'use strict';
const byId = id => document.getElementById(id);
const send = (op, args = {}) => window.ipc.postMessage(JSON.stringify({op, ...args}));
const strings = {
 ru: {new:'Новая вкладка',close:'Закрыть вкладку',back:'Назад',forward:'Вперёд',reload:'Обновить',address:'Адрес или поисковый запрос',query:'Поиск в DuckDuckGo или адрес сайта',submit:'Перейти',quick:'Быстрый доступ',theme:'Тема',system:'Системная',light:'Светлая',dark:'Тёмная',language:'Switch to English',invalid:'Проверьте адрес. Доступны сайты HTTP и HTTPS.',blocked:'Открытие внешнего адреса заблокировано.',download:'Загрузки файлов отключены в этой версии.',popup:'Новое окно заблокировано.',network:'Не удалось загрузить страницу. Проверьте адрес и соединение, затем обновите вкладку.',operation:'Не удалось выполнить действие. Повторите попытку.'},
 en: {new:'New tab',close:'Close tab',back:'Back',forward:'Forward',reload:'Reload',address:'Address or search',query:'Search DuckDuckGo or enter a website',submit:'Go',quick:'Quick access',theme:'Theme',system:'System',light:'Light',dark:'Dark',language:'Переключить на русский',invalid:'Check the address. HTTP and HTTPS websites are supported.',blocked:'External address blocked.',download:'File downloads are disabled in this version.',popup:'New window blocked.',network:'Page could not load. Check the address and connection, then reload.',operation:'The action failed. Try again.'}
};
Object.assign(strings.ru,{history:'История',bookmarks:'Закладки',bookmark:'Добавить в закладки',library:'Библиотека',dismiss:'Закрыть панель',remove:'Удалить запись',empty:'Записей пока нет',prevPage:'Предыдущая страница',nextPage:'Следующая страница'});
Object.assign(strings.en,{history:'History',bookmarks:'Bookmarks',bookmark:'Add bookmark',library:'Library',dismiss:'Close panel',remove:'Remove entry',empty:'No entries yet',prevPage:'Previous page',nextPage:'Next page'});
Object.assign(strings.ru,{settings:'Настройки',engineLabel:'Поисковая система',restoreLabel:'Восстанавливать вкладки при запуске'});
Object.assign(strings.en,{settings:'Settings',engineLabel:'Search engine',restoreLabel:'Restore tabs on startup'});
byId('settings').onclick=()=>send('settings');
byId('restore').onchange=e=>send('setRestore',{enabled:e.target.checked});
byId('searchEngine').onchange=e=>send('setSearch',{engine:e.target.value});
let currentList = null;
const openList = (list,page=0) => send('library',{list,page});
for(const list of ['history','bookmarks']) byId(list).onclick=()=>openList(list);
byId('library').onclick=()=>openList('history');
byId('dismiss').onclick=()=>send('dismiss');
byId('bookmark').onclick=()=>send('bookmark');
byId('prevPage').onclick=()=>openList(currentList.list,currentList.page-1);
byId('nextPage').onclick=()=>openList(currentList.list,currentList.page+1);
function drawLibrary(data,l,settings,startup) {
 currentList=data;
 byId('desk').hidden=!data && !settings;
 if(!data && !settings) return;
 byId('deskTitle').textContent=l[settings?'settings':data.list];
 byId('rows').hidden=!data;byId('paging').hidden=!data;
 byId('options').hidden=!settings;byId('settings').textContent=l.settings;
 byId('settings').setAttribute('aria-pressed',String(settings));
 for(const name of ['engineLabel','restoreLabel']) byId(name).textContent=l[name];
 byId('restore').checked=startup.restore;byId('searchEngine').value=startup.search;
 for(const list of ['history','bookmarks']) {
   byId(list).textContent=l[list]; byId(list).setAttribute('aria-pressed',String(list===data?.list));
 }
 if(!data) return;
 const fragment=document.createDocumentFragment();
 for(const entry of data.rows){
   const row=document.createElement('div'), open=document.createElement('button'), title=document.createElement('strong'), detail=document.createElement('small'), remove=document.createElement('button');
   row.className='entry'; open.className='openEntry'; title.textContent=entry.title||entry.url;
   detail.textContent=new Date(entry.created*1000).toLocaleString(document.documentElement.lang)+' · '+entry.url;
   open.append(title,detail);open.onclick=()=>send('navigate',{value:entry.url});
   remove.textContent='×';label(remove,l.remove);remove.onclick=()=>send('removeEntry',{id:entry.id});
   row.append(open,remove);fragment.append(row);
 }
 if(!data.rows.length) fragment.append(document.createTextNode(l.empty));
 byId('rows').replaceChildren(fragment);byId('prevPage').disabled=data.page===0;byId('nextPage').disabled=!data.more;
}
let active, dirty = false, previousTabs = '';
const address = byId('address');
address.oninput = () => { dirty = true; };
address.onblur = () => { dirty = false; if (address.dataset.url !== undefined) address.value = address.dataset.url; };
window.focusAddress = () => { address.focus(); address.select(); };
for (const id of ['new','back','forward','reload','theme','language']) byId(id).onclick = () => send(id);
for (const [form, field] of [['bar','address'],['searchbar','query']]) {
 byId(form).onsubmit = e => { e.preventDefault(); const value = byId(field).value; dirty = false; send('navigate',{value}); };
}
for (const link of document.querySelectorAll('[data-url]')) link.onclick = () => send('navigate',{value:link.dataset.url});
function label(el, text) { el.title = text; el.setAttribute('aria-label', text); }
function drawTabs(tabs, l) {
 const key = JSON.stringify([tabs.active, l.new, tabs.items.map(t => [t.id,t.title,t.url])]);
 if (key === previousTabs) return;
 previousTabs = key;
 const strip = byId('tabs');
 const fragment = document.createDocumentFragment();
 for (const t of tabs.items) {
   const box = document.createElement('div'), select = document.createElement('button'), close = document.createElement('button');
   box.className = t.id === tabs.active ? 'tab active' : 'tab';
   select.setAttribute('role','tab'); select.setAttribute('aria-selected', String(t.id === tabs.active));
   select.textContent = t.title || t.url || l.new; select.title = select.textContent;
   select.onclick = () => send('select',{id:t.id});
   close.textContent = '×'; label(close, l.close); close.onclick = () => send('close',{id:t.id});
   box.append(select,close); fragment.append(box);
 }
 strip.replaceChildren(fragment);
 strip.querySelector('.active')?.scrollIntoView({block:'nearest',inline:'nearest'});
}
window.render = ({tabs,prefs,home,library,settings,startup}) => {
 const t = tabs.items.find(t => t.id === tabs.active), l = strings[prefs.language];
 document.documentElement.lang = prefs.language; document.documentElement.dataset.theme = prefs.theme;
 byId('home').hidden = !home || !!library || settings;
 drawLibrary(library,l,settings,startup);byId('bookmark').disabled=!t.url;
 for(const id of ['library','bookmark','dismiss','nextPage','prevPage']) label(byId(id),l[id]);
 if (active !== t.id) { dirty = false; byId('query').value = ''; }
 active = t.id; address.dataset.url = t.url;
 if (!dirty) address.value = t.url;
 for (const id of ['new','back','forward','reload','language','submit']) label(byId(id),l[id]);
 label(byId('theme'), l.theme + ' · ' + l[prefs.theme]);
 byId('language').textContent = prefs.language === 'ru' ? 'EN' : 'RU';
 for (const field of ['address','query']) { byId(field).placeholder = l[field]; label(byId(field),l[field]); }
 byId('quick').textContent = l.quick;
 byId('back').disabled = !t.back; byId('forward').disabled = !t.forward; byId('reload').disabled = home;
 byId('status').textContent = l[t.error] || ''; byId('status').hidden = !t.error;
 const engineName={duckduckgo:'DuckDuckGo',google:'Google',bing:'Bing'}[startup.search];
 byId('query').placeholder=l.query.replace('DuckDuckGo',engineName);
 label(byId('query'),byId('query').placeholder);
 drawTabs(tabs,l);
};
send('ready');
