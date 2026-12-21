import { renderSplit } from './split.js';
import { renderSpaces } from './spaces.js';
import { renderWidgets } from './widgets.js';
import { renderTheme } from './themes.js';
import { renderCommands } from './commands.js';
import { renderDashboard } from './dashboard.js';
import { renderTabs } from './tabs.js';
import { renderOptions } from './options.js';
const byId = id => document.getElementById(id);
const send = (op, args = {}) => window.ipc.postMessage(JSON.stringify({op, ...args}));
const strings = {
 ru: {new:'Новая вкладка',close:'Закрыть вкладку',back:'Назад',forward:'Вперёд',reload:'Обновить',address:'Адрес или поисковый запрос',query:'Поиск в DuckDuckGo или адрес сайта',submit:'Перейти',quick:'Быстрый доступ',theme:'Тема',system:'Системная',light:'Светлая',dark:'Тёмная',language:'Switch to English',invalid:'Проверьте адрес. Доступны сайты HTTP и HTTPS, без логина и пароля в адресе.',blocked:'Открытие внешнего адреса заблокировано.',download:'Загрузки файлов отключены в этой версии.',popup:'Новое окно заблокировано.',network:'Не удалось загрузить страницу. Проверьте адрес и соединение, затем обновите вкладку.',operation:'Не удалось выполнить действие. Повторите попытку.'},
 en: {new:'New tab',close:'Close tab',back:'Back',forward:'Forward',reload:'Reload',address:'Address or search',query:'Search DuckDuckGo or enter a website',submit:'Go',quick:'Quick access',theme:'Theme',system:'System',light:'Light',dark:'Dark',language:'Переключить на русский',invalid:'Check the address. HTTP and HTTPS websites without a login in the address are supported.',blocked:'External address blocked.',download:'File downloads are disabled in this version.',popup:'New window blocked.',network:'Page could not load. Check the address and connection, then reload.',operation:'The action failed. Try again.'}
};
Object.assign(strings.ru,{history:'История',bookmarks:'Закладки',bookmark:'Добавить в закладки',library:'Библиотека',dismiss:'Закрыть панель',remove:'Удалить запись',empty:'Записей пока нет',prevPage:'Предыдущая страница',nextPage:'Следующая страница'});
Object.assign(strings.en,{history:'History',bookmarks:'Bookmarks',bookmark:'Add bookmark',library:'Library',dismiss:'Close panel',remove:'Remove entry',empty:'No entries yet',prevPage:'Previous page',nextPage:'Next page'});
Object.assign(strings.ru,{settings:'Настройки',engineLabel:'Поисковая система',restoreLabel:'Восстанавливать вкладки при запуске'});
Object.assign(strings.en,{settings:'Settings',engineLabel:'Search engine',restoreLabel:'Restore tabs on startup'});
Object.assign(strings.ru,{sand:'Песок',ocean:'Океан'});
Object.assign(strings.en,{sand:'Sand',ocean:'Ocean'});
const palettes = document.querySelectorAll('[data-palette]');
for (const button of palettes) {
 button.onclick = () => { byId('cancelTheme').click(); send('setTheme',{theme:button.dataset.palette}); };
}
byId('settings').onclick=()=>send('settings');
byId('restore').onchange=e=>send('setRestore',{enabled:e.target.checked});
byId('searchEngine').onchange=e=>send('setSearch',{engine:e.target.value});
Object.assign(strings.ru,{
 downloads:'Загрузки',download:'Загрузка недоступна. Проверьте адрес файла и количество активных загрузок.',
 pending:'Сохранить файл в RuxData\\Downloads?',running:'Загрузка',failed:'Не удалось сохранить файл',
 completed:'Готово',reveal:'Показать в папке',cancelled:'Отменено',save:'Сохранить',cancel:'Отменить',noFiles:'В этом сеансе загрузок пока нет',code:'Код WebView2'
});
Object.assign(strings.en,{
 downloads:'Downloads',download:'Download unavailable. Check the address and the number of active downloads.',
 pending:'Save this file in RuxData\\Downloads?',running:'Downloading',failed:'Could not save file',
 completed:'Completed',reveal:'Show in folder',cancelled:'Cancelled',save:'Save',cancel:'Cancel',noFiles:'No downloads this session',code:'WebView2 code'
});
byId('downloads').onclick=()=>send('downloads');

function sizeText(bytes) {
 if(bytes<1024) return bytes+' B';
 if(bytes<1048576) return (bytes/1024).toFixed(1)+' KiB';
 return (bytes/1048576).toFixed(2)+' MiB';
}
function updateProgress(row,item,l) {
 const progress=row.querySelector('progress');
 let text=l.running+' · '+sizeText(item.bytes);
 if(item.total>0) {
   progress.max=item.total;
   progress.value=item.bytes;
   text+=' / '+sizeText(item.total)+' · '+Math.floor(100*item.bytes/item.total)+'%';
 }
 row.querySelector('.running').textContent=text;
}
function drawTransfers(items,l) {
 const container=byId('transfers');
 container.hidden=!items;
 if(!items) return;
 if(!items.length) { container.textContent=l.noFiles; container.dataset.signature=''; return; }
 const signature=JSON.stringify([document.documentElement.lang,items.map(i=>[i.id,i.state])]);
 const rebuild=container.dataset.signature!==signature;
 const fragment=document.createDocumentFragment();
 for(const item of items) {
   const previous=container.querySelector('[data-id="'+item.id+'"]');
   if(!rebuild && previous) {
     if(item.state==='running') updateProgress(previous,item,l);
     continue;
   }
   const row=document.createElement('article');
   row.className='transfer';
   row.dataset.id=String(item.id);
   function append(tag,text) {
     const node=document.createElement(tag);
     node.textContent=text;
     row.append(node);
     return node;
   }
   append('h3',item.name);
   append('p',item.origin);
   let status=l[item.state];
   if(item.state==='running'||item.state==='completed') {
     status+=' · '+sizeText(item.bytes);
     if(item.total>0) status+=' / '+sizeText(item.total)+' · '+Math.floor(100*item.bytes/item.total)+'%';
   }
   if(item.error!=null) status+=' · '+l.code+' '+item.error;
   append('p',status).className=item.state;
   if(item.state==='running') {
     const meter=append('progress','');
     label(meter,item.name);
     if(item.total>0) {meter.max=item.total;meter.value=item.bytes;}
   }
   if(item.state==='completed') {
     append('p',item.destination);
     append('button',l.reveal).onclick=()=>send('reveal',{id:item.id});
   }
   if(item.state==='pending') {
     const save=append('button',l.save);
     save.className='save';
     save.onclick=()=>send('decide',{id:item.id,accept:true});
   }
   if(['pending','running'].includes(item.state)) {
     append('button',l.cancel).onclick=()=>send('decide',{id:item.id,accept:false});
   }
   fragment.append(row);
 }
 if(rebuild) {container.replaceChildren(fragment);container.dataset.signature=signature;}
}
Object.assign(strings.ru,{crashed:'Страница перестала работать. Нажмите «Обновить», чтобы открыть её снова.'});
Object.assign(strings.en,{crashed:'The page stopped working. Press Reload to open it again.'});
Object.assign(strings.ru,{session:'Список прошлых вкладок повреждён и не открыт. Копия сохранена в папке RuxData, файл session-damaged.'});
Object.assign(strings.en,{session:'The previous tab list is damaged and was not opened. A copy is kept in RuxData as session-damaged.'});
Object.assign(strings.ru,{clear:'Очистить историю',clearConfirm:'Удалить все записи? Нажмите ещё раз',clearHint:'Удаляет записи истории Rux. Закладки, cookies и вход на сайты останутся.'});
Object.assign(strings.en,{clear:'Clear history',clearConfirm:'Delete all entries? Press again',clearHint:'Deletes Rux history entries. Bookmarks, cookies and sign-ins stay.'});
// The first press asks, the second one deletes. Leaving the button takes the question back.
const clear = byId('clearHistory');
function askClear(ask) {
 clear.toggleAttribute('data-confirm',ask);
 const l=strings[document.documentElement.lang];
 clear.textContent=ask?l.clearConfirm:l.clear;
}
clear.onclick=()=>{ if(clear.hasAttribute('data-confirm')) {askClear(false);send('clearHistory');} else askClear(true); };
clear.onblur=()=>askClear(false);
let currentList = null;
const openList = (list,page=0) => send('library',{list,page});
for(const list of ['history','bookmarks']) byId(list).onclick=()=>openList(list);
byId('library').onclick=()=>openList('history');
byId('dismiss').onclick=()=>send('dismiss');
byId('bookmark').onclick=()=>send('bookmark');
byId('prevPage').onclick=()=>openList(currentList.list,currentList.page-1);
byId('nextPage').onclick=()=>openList(currentList.list,currentList.page+1);
function drawLibrary(data,l,settings,startup,downloads) {
 currentList=data;
 byId('desk').hidden=!data && !settings && !downloads;
 if(byId('desk').hidden) return;
 drawTransfers(downloads,l);
 byId('downloads').textContent=l.downloads;
 byId('downloads').setAttribute('aria-pressed',String(!!downloads));
 byId('deskTitle').textContent=l[downloads?'downloads':settings?'settings':data.list];
 byId('rows').hidden=!data;byId('paging').hidden=!data;
 byId('options').hidden=!settings;byId('settings').textContent=l.settings;
 byId('settings').setAttribute('aria-pressed',String(settings));
 for(const name of ['engineLabel','restoreLabel']) byId(name).textContent=l[name];
 byId('restore').checked=startup.restore;byId('searchEngine').value=startup.search;
 for(const list of ['history','bookmarks']) {
   byId(list).textContent=l[list]; byId(list).setAttribute('aria-pressed',String(list===data?.list));
 }
 const erasable=data?.list==='history' && data.rows.length>0;
 clear.hidden=!erasable;clear.title=l.clearHint;
 askClear(erasable && clear.hasAttribute('data-confirm'));
 if(!data) return;
 const fragment=document.createDocumentFragment();
 for(const entry of data.rows){
   const row=document.createElement('div'), open=document.createElement('button'), title=document.createElement('strong'), detail=document.createElement('small'), remove=document.createElement('button');
   row.className='entry'; open.className='openEntry'; title.textContent=entry.title||entry.url;
   detail.textContent=(entry.created==null?'':new Date(entry.created*1000).toLocaleString(document.documentElement.lang)+' · ')+entry.url;
   open.append(title,detail);open.onclick=()=>send('navigate',{value:entry.url});
   remove.textContent='×';label(remove,l.remove);remove.onclick=()=>send('removeEntry',{id:entry.id});
   row.append(open);
   if(data.list==='bookmarks') {
     const favorite=document.createElement('button');
     favorite.textContent=entry.favorite?'★':'☆';
     favorite.setAttribute('aria-pressed',String(entry.favorite));
     label(favorite,document.documentElement.lang==='ru'?'Избранное Dashboard':'Dashboard favorite');
     favorite.onclick=()=>send('favorite',{id:entry.id,enabled:!entry.favorite});
     row.append(favorite);
   }
   row.append(remove);fragment.append(row);
 }
 if(!data.rows.length) fragment.append(document.createTextNode(l.empty));
 byId('rows').replaceChildren(fragment);byId('prevPage').disabled=data.page===0;byId('nextPage').disabled=!data.more;
}
Object.assign(strings.ru,{pin:'Закрепить вкладку',unpin:'Открепить вкладку',pinned:'Закреплена'});
Object.assign(strings.en,{pin:'Pin tab',unpin:'Unpin tab',pinned:'Pinned'});
byId('pin').onclick=()=>send('togglePin');
let active, dirty = false, submitted = null;
Object.assign(strings.ru,{newQuery:'Что найти или какой сайт открыть? Новая вкладка появится по Enter',newClose:'Закрыть строку, текст сохранится'});
Object.assign(strings.en,{newQuery:'Search or enter a website. Enter opens it in a new tab',newClose:'Close, the text is kept'});
// The line of a tab that does not exist yet. Unsent text stays in the field after closing.
window.focusNew = () => { byId('newQuery').focus(); byId('newQuery').select(); };
byId('newTab').onsubmit = e => { e.preventDefault(); if (byId('newQuery').value.trim()) send('openNew',{value:byId('newQuery').value}); };
byId('newTab').onkeydown = e => { if (e.key === 'Escape') { e.preventDefault(); send('dismiss'); } };
byId('newClose').onclick = () => send('dismiss');
byId('zoom').onclick = () => send('zoom',{step:0});
let sentTabs = 0;
function drawNewTab(draft,tabs,l) {
 const line = byId('newTab'), opened = draft && line.hidden, field = byId('newQuery');
 // A new tab after the line was used means that its text has been sent.
 if (!draft && !line.hidden && tabs.items.length > sentTabs) field.value = '';
 sentTabs = tabs.items.length;
 line.hidden = !draft;
 field.placeholder = l.newQuery;
 label(field,l.newQuery);
 label(byId('newClose'),l.newClose);
 byId('newError').textContent = draft?.invalid ? l.invalid : '';
 byId('new').setAttribute('aria-expanded',String(!!draft));
 if (opened) window.focusNew();
}
const address = byId('address');
address.oninput = () => { dirty = true; };
address.onblur = () => { dirty = false; if (address.dataset.url !== undefined) address.value = address.dataset.url; };
window.focusAddress = () => { address.focus(); address.select(); };
for (const id of ['new','back','forward','reload','theme','language']) byId(id).onclick = () => send(id);
for (const [form, field] of [['bar','address'],['searchbar','query']]) {
 byId(form).onsubmit = e => { e.preventDefault(); const value = byId(field).value; dirty = false; submitted = value; send('navigate',{value}); };
}
byId('translate').onclick = () => send('translate');
Object.assign(strings.ru,{translate:'Перевести страницу'});
Object.assign(strings.en,{translate:'Translate page'});
function label(el, text) { el.title = text; el.setAttribute('aria-label', text); }
window.render = ({draft,tabs,prefs,home,library,settings,startup,downloads,groupsOpen,commandsOpen,spaces,spacesOpen,splitOpen,options,update,version}) => {
 const t = tabs.items.find(t => t.id === tabs.active), l = strings[prefs.language];
 document.documentElement.lang = prefs.language; document.documentElement.dataset.theme = prefs.theme;
 byId('home').hidden = !home || splitOpen || spacesOpen || commandsOpen || groupsOpen || !!library || settings || !!downloads;
 renderOptions({options,update,version,settings,language:prefs.language,byId,send,label});
 byId('translate').disabled = !t.url; label(byId('translate'),l.translate);
 renderSplit({open:splitOpen,tabs,l,language:prefs.language,send,byId,label});
 renderSpaces({spaces,tabs,open:spacesOpen,l,language:prefs.language,send,byId,label});
 renderCommands({open:commandsOpen,tabs,l,language:prefs.language,send,byId,label});
 renderWidgets({visible:!byId('home').hidden,language:prefs.language,l,byId,send});
 renderDashboard({tabs,visible:!byId('home').hidden,language:prefs.language,l,byId,send});
 drawLibrary(library,l,settings,startup,downloads);byId('bookmark').disabled=!t.url;
 for(const id of ['library','bookmark','dismiss','nextPage','prevPage']) label(byId(id),l[id]);
 if (active !== t.id) { dirty = false; submitted = null; byId('query').value = ''; }
 active = t.id; address.dataset.url = t.url;
 if (t.error === 'invalid' && submitted !== null) { address.value = submitted; dirty = true; submitted = null; }
 if (!dirty) address.value = t.url;
 for (const id of ['new','back','forward','reload','language','submit']) label(byId(id),l[id]);
 if (settings) for (const button of palettes) {
   button.textContent = l[button.dataset.palette];
   button.setAttribute('aria-pressed',String(!prefs.colors && prefs.theme===button.dataset.palette));
 }
 const custom = renderTheme({prefs,settings,byId,send});
 label(byId('theme'), l.theme + ' · ' + (custom||l[prefs.theme]));
 byId('language').textContent = prefs.language === 'ru' ? 'EN' : 'RU';
 for (const field of ['address','query']) { byId(field).placeholder = l[field]; label(byId(field),l[field]); }
 byId('quick').textContent = l.quick;
 byId('back').disabled = !t.back; byId('forward').disabled = !t.forward; byId('reload').disabled = home && !t.url;
 byId('status').textContent = (t.error==='translate' ? (prefs.language==='ru'?'Эту страницу перевести нельзя: переводчик открывает только сайты из интернета.':'This page cannot be translated: the service opens only public websites.') : l[t.error]) || ''; byId('status').hidden = !t.error;
 const engineName={duckduckgo:'DuckDuckGo',google:'Google',bing:'Bing'}[startup.search];
 byId('query').placeholder=l.query.replace('DuckDuckGo',engineName);
 label(byId('query'),byId('query').placeholder);
 label(byId('pin'),(t.pinned?l.unpin:l.pin)+' (Ctrl+Shift+P)');
 byId('pin').setAttribute('aria-pressed',String(t.pinned));
 drawNewTab(draft,tabs,l);
 byId('zoom').hidden = home || !t.zoom || t.zoom === 100;
 byId('zoom').textContent = t.zoom + '%'; label(byId('zoom'),prefs.language==='ru'?'Вернуть масштаб 100%':'Reset zoom');
 renderTabs({tabs,groupsOpen,language:prefs.language,l,byId,send,label});
};
send('ready');
