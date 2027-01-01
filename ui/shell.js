import { renderSplit } from './split.js';
import { renderSpaces } from './spaces.js';
import { renderWidgets } from './widgets.js';
import { renderTheme } from './themes.js';
import { renderCommands } from './commands.js';
import { renderDashboard } from './dashboard.js';
import { renderTabs } from './tabs.js';
import { renderOptions, saveOptions } from './options.js';
import { holdWhilePressed } from './hold.js';
import { countBlocked, renderLists, renderShield } from './guard.js';
import { renderQuestion, renderRights } from './permissions.js';
import { renderExtensions, storeItem } from './extensions.js';
import { addSites, icon, readable, setIcon, siteIcon } from './icons.js';
import { attach, listen } from './suggest.js';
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

function emptyNote(text) {
 const note=document.createElement('p');
 note.className='empty';
 note.textContent=text;
 return note;
}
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
 if(!items.length) { container.replaceChildren(emptyNote(l.noFiles)); container.dataset.signature=''; return; }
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
byId('addons').onclick=()=>send('extensions');
byId('dismiss').onclick=()=>send('dismiss');
byId('bookmark').onclick=()=>send('bookmark');
byId('prevPage').onclick=()=>openList(currentList.list,currentList.page-1);
byId('nextPage').onclick=()=>openList(currentList.list,currentList.page+1);
/** A name beside the picture that is set once from `data-glyph`. */
function caption(id,text) {
 const node=byId(id);
 if(node.dataset.text===text) return;
 node.dataset.text=text;
 node.replaceChildren(icon(node.dataset.glyph),text);
}
function drawLibrary(data,l,settings,startup,downloads,extensions) {
 currentList=data;
 byId('desk').hidden=!data && !settings && !downloads && !extensions;
 if(byId('desk').hidden) return;
 drawTransfers(downloads,l);
 caption('downloads',l.downloads);
 caption('addons',l.extensions);
 byId('addons').setAttribute('aria-pressed',String(!!extensions));
 byId('sections').hidden=!settings;
 byId('downloads').setAttribute('aria-pressed',String(!!downloads));
 byId('deskTitle').textContent=l[extensions?'extensions':downloads?'downloads':settings?'settings':data.list];
 byId('rows').hidden=!data;byId('paging').hidden=!data;
 byId('options').hidden=!settings;caption('settings',l.settings);
 byId('settings').setAttribute('aria-pressed',String(settings));
 for(const name of ['engineLabel','restoreLabel']) byId(name).textContent=l[name];
 byId('restore').checked=startup.restore;byId('searchEngine').value=startup.search;
 for(const list of ['history','bookmarks']) {
   caption(list,l[list]); byId(list).setAttribute('aria-pressed',String(list===data?.list));
 }
 const erasable=data?.list==='history' && data.rows.length>0;
 clear.hidden=!erasable;clear.title=l.clearHint;
 askClear(erasable && clear.hasAttribute('data-confirm'));
 if(!data) {clear.hidden=true;return;}
 let day='';
 const now=new Date(), date=d=>d.toLocaleDateString(document.documentElement.lang,{weekday:'long',day:'numeric',month:'long',...(d.getFullYear()===now.getFullYear()?{}:{year:'numeric'})});
 const fragment=document.createDocumentFragment();
 for(const entry of data.rows){
   const row=document.createElement('div'), open=document.createElement('button'), words=document.createElement('span'), title=document.createElement('strong'), detail=document.createElement('small'), remove=document.createElement('button');
   const created=entry.created==null?null:new Date(entry.created*1000);
   if(data.list==='history' && created && date(created)!==day) {
     day=date(created);
     const head=document.createElement('h3');
     head.textContent=day;
     fragment.append(head);
   }
   row.className='entry'; open.className='openEntry'; words.className='words'; title.textContent=entry.title||entry.url;
   detail.textContent=readable(entry.url);
   words.append(title,detail);
   open.append(siteIcon(entry.url),words);
   if(data.list==='history' && created) {
     const time=document.createElement('time');
     time.textContent=created.toLocaleTimeString(document.documentElement.lang,{hour:'2-digit',minute:'2-digit'});
     open.append(time);
   }
   open.onclick=()=>send('navigate',{value:entry.url});
   remove.className='icon';remove.append(icon('close'));label(remove,l.remove);remove.onclick=()=>send('removeEntry',{id:entry.id});
   row.append(open);
   if(data.list==='bookmarks') {
     const favorite=document.createElement('button');
     favorite.className='icon';
     favorite.append(icon('star',entry.favorite));
     favorite.setAttribute('aria-pressed',String(entry.favorite));
     label(favorite,document.documentElement.lang==='ru'?'Избранное Dashboard':'Dashboard favorite');
     favorite.onclick=()=>send('favorite',{id:entry.id,enabled:!entry.favorite});
     row.append(favorite);
   }
   row.append(remove);fragment.append(row);
 }
 if(!data.rows.length) fragment.append(emptyNote(l.empty));
 byId('rows').replaceChildren(fragment);byId('prevPage').disabled=data.page===0;byId('nextPage').disabled=!data.more;
 byId('paging').hidden=data.page===0 && !data.more;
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
for (const id of ['new','back','forward','theme','language']) byId(id).onclick = () => send(id);
const pictures = {new:'plus',back:'back',forward:'forward',translate:'translate',pin:'pin',theme:'theme',language:'language',arrivals:'download',extensions:'puzzle',menu:'more',newClose:'close',shieldClose:'close',permitLater:'close',submit:'forward',dismiss:'close',prevPage:'back',nextPage:'forward',minimize:'minimize',quit:'close'};
for (const [id,name] of Object.entries(pictures)) setIcon(byId(id),name);
for (const node of document.querySelectorAll('.lead')) node.append(icon(node.dataset.glyph));
byId('arrivals').onclick = () => send(byId('arrivals').getAttribute('aria-pressed') === 'true' ? 'dismiss' : 'downloads');
byId('extensions').onclick = () => send(byId('extensions').getAttribute('aria-pressed') === 'true' ? 'dismiss' : 'extensions');
byId('menu').onclick = () => { const place = byId('menu').getBoundingClientRect(); send('menu',{x:place.right,y:document.querySelector('.tools').getBoundingClientRect().bottom - 2}); };
for (const [id,action] of [['minimize','minimize'],['maximize','maximize'],['quit','close']]) byId(id).onclick = () => send('window',{action});
byId('edge').onmousedown = e => { if (e.button === 0) send('window',{action:'edge'}); };
let last;
window.blocked = countBlocked;
const painter = holdWhilePressed(state => drawState(state),document);
window.render = painter.render;
window.redraw = painter.redraw;
window.addIcons = data => { addSites(data); painter.refresh(); };
const context = () => ({tabs:last.tabs.items,active:last.tabs.active,language:last.prefs.language,engine:{duckduckgo:'DuckDuckGo',google:'Google',bing:'Bing'}[last.startup.search]});
const go = value => { dirty = false; send('navigate',{value}); };
attach({field:byId('address'),anchor:byId('bar'),send,context,open:value => { byId('address').blur(); go(value); }});
attach({field:byId('query'),anchor:byId('searchbar'),send,context,open:go});
attach({field:byId('newQuery'),anchor:byId('newTab'),send,context,open:value => { byId('newQuery').value = value; send('openNew',{value}); }});
listen();
function drawSite(t,l) {
 const node = byId('siteIcon'), secure = /^https:/.test(t.url), key = !t.url ? 'search' : secure ? 'lock' : 'warn';
 setIcon(node,key);
 node.title = !t.url ? '' : secure ? l.secure : l.insecure;
}
for (const [form, field] of [['bar','address'],['searchbar','query']]) {
 byId(form).onsubmit = e => { e.preventDefault(); const value = byId(field).value; dirty = false; submitted = value; send('navigate',{value}); };
}
byId('translate').onclick = () => send('translate');
Object.assign(strings.ru,{translate:'Перевести страницу',extensions:'Расширения',menu:'Меню Rux',minimize:'Свернуть',maximize:'Развернуть',restoreWindow:'Восстановить размер',quit:'Закрыть',stop:'Остановить загрузку',bookmarked:'Страница в закладках',secure:'Соединение защищено',insecure:'Соединение не защищено: не вводите здесь пароли'});
Object.assign(strings.en,{translate:'Translate page',extensions:'Extensions',menu:'Rux menu',minimize:'Minimize',maximize:'Maximize',restoreWindow:'Restore',quit:'Close',stop:'Stop loading',bookmarked:'This page is bookmarked',secure:'The connection is secure',insecure:'The connection is not secure: do not enter passwords here'});
function label(el, text) { el.title = text; el.setAttribute('aria-label', text); }
const drawState = state => {
 const {draft,tabs,prefs,home,library,settings,startup,downloads,groupsOpen,commandsOpen,spaces,spacesOpen,splitOpen,options,update,version,extensions,photoError,maximized,transfers,arrivals,menu,question,rights,shield,lists} = state;
 last = state;
 const t = tabs.items.find(t => t.id === tabs.active), l = strings[prefs.language];
 document.documentElement.lang = prefs.language; document.documentElement.dataset.theme = prefs.theme;
 byId('home').hidden = !home || splitOpen || spacesOpen || commandsOpen || groupsOpen || !!library || settings || !!downloads || !!extensions;
 renderOptions({options,photoError,prefs,update,version,settings,language:prefs.language,byId,send,label});
 renderQuestion({question,language:prefs.language,send,byId,label});
 renderShield({shield,language:prefs.language,send,byId,label});
 renderLists({lists,options,language:prefs.language,byId,save:change => saveOptions(change,send)});
 renderRights({rights,language:prefs.language,send,byId,label});
 byId('translate').disabled = !t.url; label(byId('translate'),l.translate);
 renderSplit({open:splitOpen,tabs,l,language:prefs.language,send,byId,label});
 renderSpaces({spaces,tabs,open:spacesOpen,l,language:prefs.language,send,byId,label});
 renderCommands({open:commandsOpen,tabs,l,language:prefs.language,send,byId,label});
 renderWidgets({visible:!byId('home').hidden,language:prefs.language,l,byId,send});
 renderDashboard({tabs,visible:!byId('home').hidden,language:prefs.language,l,byId,send});
 drawLibrary(library,l,settings,startup,downloads,extensions);
 renderExtensions({data:extensions,language:prefs.language,send,byId,label});
 byId('bookmark').disabled=!t.url;
 for(const id of ['bookmark','dismiss','nextPage','prevPage']) label(byId(id),l[id]);
 if (active !== t.id) { dirty = false; submitted = null; byId('query').value = ''; }
 active = t.id; address.dataset.url = readable(t.url);
 if (t.error === 'invalid' && submitted !== null) { address.value = submitted; dirty = true; submitted = null; }
 if (!dirty) address.value = address.dataset.url;
 for (const id of ['new','back','forward','language','submit','extensions','menu','minimize','quit']) label(byId(id),l[id]);
 label(byId('arrivals'),l.downloads);
 const busy = t.loading && !t.error && !t.sleeping;
 setIcon(byId('reload'),busy ? 'close' : 'reload');
 label(byId('reload'),busy ? l.stop : l.reload);
 byId('reload').onclick = () => send(busy ? 'stop' : 'reload');
 document.documentElement.toggleAttribute('data-maximized',maximized);
 setIcon(byId('maximize'),maximized ? 'restore' : 'maximize');
 label(byId('maximize'),maximized ? l.restoreWindow : l.maximize);
 byId('menu').setAttribute('aria-expanded',String(menu));
 byId('arrivals').hidden = !arrivals && !downloads;
 byId('arrivals').toggleAttribute('data-busy',transfers);
 byId('arrivals').setAttribute('aria-pressed',String(!!downloads));
 byId('extensions').setAttribute('aria-pressed',String(!!extensions));
 setIcon(byId('bookmark'),'star',!!state.bookmarked);
 byId('bookmark').setAttribute('aria-pressed',String(!!state.bookmarked));
 label(byId('bookmark'),state.bookmarked ? l.bookmarked : l.bookmark);
 const item = storeItem(t.url);
 byId('install').hidden = !item || !!extensions;
 byId('install').textContent = prefs.language === 'ru' ? 'Установить в Rux' : 'Add to Rux';
 byId('install').onclick = () => send('extension',{action:{kind:'add',value:item}});
 drawSite(t,l);
 if (settings) for (const button of palettes) {
   button.textContent = l[button.dataset.palette];
   button.setAttribute('aria-pressed',String(!prefs.colors && prefs.theme===button.dataset.palette));
 }
 const custom = renderTheme({prefs,options,settings,byId,send});
 label(byId('theme'), l.theme + ' · ' + (custom||l[prefs.theme]));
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
