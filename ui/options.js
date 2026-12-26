import { icon, iconVersion, setIcon, siteIcon } from './icons.js';
import { drawScene, scenes } from './scenes.js';
// Look, passwords, translation and updates. Every change is saved at once.
const words = {
 ru:{look:'Внешний вид',presets:'Готовые наборы цветов',left:'Вкладки слева столбиком',compact:'Компактная панель',size:'Размер интерфейса',radius:'Скругление углов',
  font:'Шрифт',fonts:{system:'Обычный',rounded:'Мягкий',serif:'С засечками',mono:'Моноширинный'},backdrop:'Фон новой вкладки',backdrops:{dusk:'Закат в горах',aurora:'Северное сияние',forest:'Туманный лес',sakura:'Сакура',lighthouse:'Маяк',winter:'Зимняя ночь',city:'Ночной город',dunes:'Дюны',glow:'Свечение',plain:'Без рисунка',dots:'Точки',grid:'Сетка',lines:'Полосы'},
  tint:'Цвета окна под обои',lookTitle:'Оформление',sceneHeading:'Обои',allSettings:'Все настройки',customize:'Оформление',addLink:'Добавить',linkName:'Название',linkUrl:'Адрес сайта',removeLink:'Убрать ссылку',cancel:'Отменить',startHeading:'Поиск и запуск',
  title:'Надпись на новой вкладке',links:'Быстрые ссылки',linksHint:'Одна ссылка в строке: название | адрес. До 12 ссылок.',saveLinks:'Сохранить ссылки',badLinks:'Не сохранено. Проверьте строку',savedLinks:'Сохранено',
  buttons:'Дополнительные кнопки на панели',parts:{spaces:'Рабочие пространства',split:'Rux Split',groups:'Группы вкладок',pin:'Закрепление',bookmark:'Закладка',translate:'Перевод',theme:'Тема',language:'Язык'},
  reset:'Вернуть обычный вид',pages:'Страницы',pageZoom:'Масштаб новых страниц',sleep:'Усыплять фоновые вкладки',never:'Никогда',minutes:'мин',
  passwordsTitle:'Пароли',passwords:'Предлагать сохранить пароль и подставлять его',passwordsHint:'Пароли хранятся в профиле Rux на этом компьютере, зашифрованы для вашей учётной записи Windows. Посмотреть их списком в Rux нельзя.',
  clear:'Удалить все пароли',clearConfirm:'Удалить без возврата? Нажмите ещё раз',cleared:'Сохранённые пароли удалены',notCleared:'Не удалось удалить пароли',
  translateTitle:'Перевод',translate:'Переводить на язык',translateHint:'Переводит Google: ему передаётся адрес страницы или выделенный текст. Не переводите личное.',
  updateTitle:'Обновления',updates:'Проверять обновления автоматически',version:'Версия',
  stages:{idle:'Проверить обновления',checking:'Проверяю…',latest:'Установлена последняя версия',available:'Обновить до',downloading:'Скачиваю',ready:'Перезапустить и обновить до',unreachable:'Страница обновлений недоступна. Повторить',failed:'Не удалось обновить. Повторить'}},
 en:{look:'Appearance',presets:'Color sets',left:'Tabs in a column on the left',compact:'Compact toolbar',size:'Interface size',radius:'Corner radius',
  font:'Font',fonts:{system:'Default',rounded:'Soft',serif:'Serif',mono:'Monospace'},backdrop:'New tab background',backdrops:{dusk:'Mountain dusk',aurora:'Northern lights',forest:'Misty forest',sakura:'Sakura',lighthouse:'Lighthouse',winter:'Winter night',city:'Night city',dunes:'Dunes',glow:'Glow',plain:'Plain',dots:'Dots',grid:'Grid',lines:'Lines'},
  tint:'Window colors match the wallpaper',lookTitle:'Look',sceneHeading:'Wallpaper',allSettings:'All settings',customize:'Customize',addLink:'Add',linkName:'Name',linkUrl:'Website address',removeLink:'Remove link',cancel:'Cancel',startHeading:'Search and startup',
  title:'New tab heading',links:'Quick links',linksHint:'One link per line: name | address. Up to 12 links.',saveLinks:'Save links',badLinks:'Not saved. Check the line',savedLinks:'Saved',
  buttons:'Extra toolbar buttons',parts:{spaces:'Workspaces',split:'Rux Split',groups:'Tab groups',pin:'Pin',bookmark:'Bookmark',translate:'Translate',theme:'Theme',language:'Language'},
  reset:'Restore the default look',pages:'Pages',pageZoom:'Zoom of new pages',sleep:'Put background tabs to sleep',never:'Never',minutes:'min',
  passwordsTitle:'Passwords',passwords:'Offer to save passwords and fill them in',passwordsHint:'Passwords stay in the Rux profile on this computer, encrypted for your Windows account. Rux has no list to view them.',
  clear:'Delete all passwords',clearConfirm:'Delete for good? Press again',cleared:'Saved passwords deleted',notCleared:'Could not delete passwords',
  translateTitle:'Translation',translate:'Translate into',translateHint:'Translated by Google: it receives the page address or the selected text. Do not translate private data.',
  updateTitle:'Updates',updates:'Check for updates automatically',version:'Version',
  stages:{idle:'Check for updates',checking:'Checking…',latest:'This is the latest version',available:'Update to',downloading:'Downloading',ready:'Restart and update to',unreachable:'The update page is unavailable. Try again',failed:'Update failed. Try again'}}
};
const parts = ['spaces','split','groups','pin','bookmark','translate','theme','language'];
const languages = {ru:'Русский',en:'English',uk:'Українська',kk:'Қазақша',de:'Deutsch',fr:'Français',es:'Español',it:'Italiano',tr:'Türkçe',zh:'中文',ja:'日本語'};
export const presets = {
 Midnight:['#8ab4ff','#0d1117','#161b22'], Sakura:['#ff8fb8','#fff3f7','#ffe3ec'], Neon:['#39ff9e','#0b0b14','#171728'], Grape:['#c79bff','#1c1428','#2a1e3d'],
 Coffee:['#e0a96d','#221a15','#33271f'], Mint:['#3fc79a','#f0faf6','#dcf2e9'], Cherry:['#ff5964','#1d0f12','#2d171b'], Paper:['#2f6fed','#ffffff','#eef1f6']
};
export const looks = {left:false,compact:false,size:100,radius:10,font:'system',backdrop:'dusk',tint:true,shown:['bookmark','translate'],title:'Rux'};

/** Links from "name | address" lines. `bad` is the number of the first wrong line. */
export function parseLinks(text) {
 const links = [], lines = text.split('\n');
 for (let i = 0; i < lines.length; i++) {
  const line = lines[i].trim();
  if (!line) continue;
  const at = line.lastIndexOf('|');
  let address = line.slice(at + 1).trim(), url;
  if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(address)) address = 'https://' + address;
  try { url = new URL(address); } catch { return {bad:i + 1}; }
  if (!/^https?:$/.test(url.protocol) || url.username || url.password) return {bad:i + 1};
  const name = (at < 0 ? '' : line.slice(0,at).trim()) || url.hostname.replace(/^www\./,'');
  if ([...name].length > 40 || links.length === 12) return {bad:i + 1};
  links.push({name,url:url.href});
 }
 return {links};
}

function add(parent, tag, props = {}) {
 const node = document.createElement(tag);
 Object.assign(node,props);
 parent.append(node);
 return node;
}

let current, built, sync = [], drawnLinks;
function build(root, w, language, send) {
 sync = [];
 root.replaceChildren();
 const save = change => send('options',{options:{...current,...change}});
 let card, heads = [];
 const row = text => { const line = add(card,'label'); add(line,'span',{textContent:text}); return line; };
 const check = (key, text) => { const box = add(row(text),'input',{type:'checkbox',id:'opt-'+key}); box.onchange = () => save({[key]:box.checked}); sync.push(o => { box.checked = o[key]; }); };
 const range = (key, text, min, max, step, unit) => {
  const line = row(text), out = add(line,'output'), bar = add(line,'input',{type:'range',min,max,step,id:'opt-'+key});
  bar.oninput = () => { out.textContent = bar.value + unit; };
  bar.onchange = () => save({[key]:Number(bar.value)});
  sync.push(o => { bar.value = o[key]; out.textContent = o[key] + unit; });
 };
 const choice = (key, text, values, number) => {
  const list = add(row(text),'select',{id:'opt-'+key});
  for (const [value,name] of values) list.append(new Option(name,value));
  list.onchange = () => save({[key]:number ? Number(list.value) : list.value});
  sync.push(o => { list.value = String(o[key]); });
 };
 const heading = text => { const block = add(root,'section',{className:'block'}); heads.push(add(block,'h2',{textContent:text})); card = add(block,'div',{className:'card'}); };

 heading(w.look);
 add(card,'p',{textContent:w.presets});
 const sets = add(card,'div',{id:'presets'});
 for (const [name,[accent,background,panel]] of Object.entries(presets)) {
  const button = add(sets,'button',{type:'button'});
  add(button,'i').style.background = `linear-gradient(135deg,${background} 50%,${accent} 50%)`;
  add(button,'span',{textContent:name});
  button.onclick = () => send('colors',{colors:{accent,background,panel}});
 }
 check('left',w.left);
 check('compact',w.compact);
 check('tint',w.tint);
 range('size',w.size,80,150,5,'%');
 range('radius',w.radius,0,20,1,' px');
 choice('font',w.font,Object.entries(w.fonts));
 choice('backdrop',w.backdrop,Object.entries(w.backdrops));
 const title = add(row(w.title),'input',{type:'text',maxLength:24,id:'opt-title'});
 title.onchange = () => save({title:title.value});
 sync.push(o => { if (document.activeElement !== title) title.value = o.title; });

 heading(w.buttons);
 for (const part of parts) {
  const box = add(row(w.parts[part]),'input',{type:'checkbox',id:'part-'+part});
  box.onchange = () => save({shown:parts.filter(p => p === part ? box.checked : current.shown.includes(p))});
  sync.push(o => { box.checked = o.shown.includes(part); });
 }
 add(add(card,'div',{className:'editActions'}),'button',{type:'button',id:'resetLook',textContent:w.reset}).onclick = () => save(looks);

 heading(w.links);
 add(card,'p',{textContent:w.linksHint});
 const text = add(card,'textarea',{id:'linkList',spellcheck:false,maxLength:8000}), line = add(card,'div',{className:'editActions'});
 text.setAttribute('aria-label',w.links);
 let shown;
 add(line,'button',{type:'button',id:'saveLinks',textContent:w.saveLinks}).onclick = () => {
  const {links,bad} = parseLinks(text.value);
  status.textContent = bad ? w.badLinks + ' ' + bad : w.savedLinks;
  if (links) { shown = undefined; save({links}); }
 };
 const status = add(line,'span',{id:'linkStatus'});
 status.setAttribute('role','status');
 // Other settings must not replace lines that are still being edited.
 sync.push(o => { const next = o.links.map(k => k.name + ' | ' + k.url).join('\n'); if (next !== shown) { shown = next; text.value = next; } });

 heading(w.pages);
 choice('pageZoom',w.pageZoom,[50,67,75,80,90,100,110,125,150,175,200].map(z => [z,z + '%']),true);
 choice('sleep',w.sleep,[0,5,10,30,60,120].map(m => [m,m ? m + ' ' + w.minutes : w.never]),true);

 heading(w.passwordsTitle);
 check('passwords',w.passwords);
 add(card,'p',{textContent:w.passwordsHint});
 const actions = add(card,'div',{className:'editActions'}), clear = add(actions,'button',{type:'button',id:'clearPasswords'}), result = add(actions,'span',{id:'passwordStatus'});
 result.setAttribute('role','status');
 const ask = on => { clear.toggleAttribute('data-confirm',on); clear.textContent = on ? w.clearConfirm : w.clear; };
 ask(false);
 clear.onclick = () => { if (clear.hasAttribute('data-confirm')) send('clearPasswords'); ask(!clear.hasAttribute('data-confirm')); };
 clear.onblur = () => ask(false);
 window.passwordsCleared = done => { result.textContent = done ? w.cleared : w.notCleared; };

 heading(w.translateTitle);
 choice('translate',w.translate,Object.entries(languages));
 add(card,'p',{textContent:w.translateHint});

 heading(w.updateTitle);
 check('updates',w.updates);
 add(card,'p',{id:'version'});
 add(add(card,'div',{className:'editActions'}),'button',{type:'button',id:'checkUpdate'});
 return heads;
}

/** Choosing a wallpaper also gives up colors chosen by hand, otherwise nothing would match. */
function wallpaper(name, prefs, send) {
 if (scenes[name] && (prefs.colors || prefs.theme !== 'system')) send('setTheme',{theme:'system'});
 send('options',{options:{...current,backdrop:name,tint:true}});
}

let drawn;
function drawScenery({options}) {
 const html = document.documentElement, scene = scenes[options.backdrop];
 html.toggleAttribute('data-scene',!!scene);
 html.toggleAttribute('data-day',!!scene?.light);
 if (scene) html.style.setProperty('--on-scene',scene.light ? '#2b2119' : '#f6f8fb'); else html.style.removeProperty('--on-scene');
 const place = document.getElementById('scene');
 // Drawn once the start page is really on screen: most tabs never show it.
 if (drawn === options.backdrop || document.getElementById('home').hidden) return;
 drawn = options.backdrop;
 place.replaceChildren(...(scene ? [drawScene(options.backdrop)] : []));
}

function drawLinks({options,w,byId,send,label}) {
 const key = JSON.stringify([options.links,w.addLink,iconVersion()]);
 if (key === drawnLinks) return;
 drawnLinks = key;
 const form = byId('linkForm'), save = links => send('options',{options:{...current,links}});
 const tile = (name, picture, open) => {
  const button = document.createElement('button');
  button.className = 'open';
  add(button,'span',{className:'tile'}).append(picture);
  add(button,'span',{textContent:name});
  button.onclick = open;
  return button;
 };
 const rows = options.links.map((link,index) => {
  const box = document.createElement('div');
  box.className = 'link';
  const open = tile(link.name,siteIcon(link.url,link.name),() => send('navigate',{value:link.url}));
  open.title = link.url;
  const drop = document.createElement('button');
  drop.className = 'drop';
  drop.append(icon('close'));
  label(drop,w.removeLink + ' · ' + link.name);
  drop.onclick = () => save(current.links.filter((_,i) => i !== index));
  box.append(open,drop);
  return box;
 });
 if (options.links.length < 12) {
  const box = document.createElement('div');
  box.className = 'link';
  box.id = 'addLink';
  box.append(tile(w.addLink,icon('plus'),() => { form.hidden = !form.hidden; if (!form.hidden) byId('linkName').focus(); }));
  rows.push(box);
 }
 byId('links').replaceChildren(...rows);
 for (const name of ['linkName','linkUrl']) { byId(name).placeholder = w[name]; label(byId(name),w[name]); }
 byId('linkSave').textContent = w.addLink;
 setIcon(byId('linkCancel'),'close');
 label(byId('linkCancel'),w.cancel);
 const close = () => { form.hidden = true; form.toggleAttribute('data-bad',false); byId('linkName').value = byId('linkUrl').value = ''; };
 byId('linkCancel').onclick = close;
 form.onkeydown = e => { if (e.key === 'Escape') close(); };
 form.onsubmit = e => {
  e.preventDefault();
  const {links} = parseLinks(byId('linkName').value.replaceAll('|',' ') + '|' + byId('linkUrl').value);
  form.toggleAttribute('data-bad',!links?.length);
  if (!links?.length) return;
  save([...current.links,...links]);
  close();
 };
}

let look = false, lookKey;
/** The panel on the start page: wallpapers, colors and the most used switches. */
function drawLook({options,prefs,language,w,byId,send,label}) {
 const panel = byId('lookPanel'), open = byId('customize');
 if (byId('home').hidden) look = false;
 panel.hidden = !look;
 open.onclick = () => { look = true; lookKey = null; window.redraw?.(); byId('lookClose').focus(); };
 byId('lookClose').onclick = () => { look = false; window.redraw?.(); };
 panel.onkeydown = e => { if (e.key === 'Escape') byId('lookClose').click(); };
 if (open.dataset.language !== language) {
  open.dataset.language = language;
  open.replaceChildren(icon('brush'));
  add(open,'span',{className:'label',textContent:w.customize});
 }
 const key = JSON.stringify([language,options,prefs]);
 if (!look || key === lookKey) return;
 lookKey = key;
 setIcon(byId('lookClose'),'close');
 label(byId('lookClose'),w.cancel);
 for (const name of ['lookTitle','sceneHeading','allSettings']) byId(name).textContent = w[name];
 byId('setHeading').textContent = w.presets;
 byId('allSettings').onclick = () => send('settings');
 const list = byId('scenes');
 if (list.dataset.language !== language) {
  list.dataset.language = language;
  list.replaceChildren(...[...Object.keys(scenes),'glow','plain'].map(name => {
   const button = document.createElement('button');
   button.dataset.scene = name;
   if (scenes[name]) button.append(drawScene(name)); else button.className = 'flat';
   add(button,'span',{textContent:w.backdrops[name]});
   return button;
  }));
 }
 for (const button of list.children) {
  button.setAttribute('aria-pressed',String(button.dataset.scene === options.backdrop));
  button.onclick = () => wallpaper(button.dataset.scene,prefs,send);
 }
 byId('sets').replaceChildren(...Object.entries(presets).map(([name,[accent,background,panel]]) => {
  const button = document.createElement('button');
  button.style.background = `linear-gradient(135deg,${background} 50%,${accent} 50%)`;
  label(button,name);
  button.setAttribute('aria-pressed',String(prefs.colors?.accent === accent && prefs.colors.background === background));
  button.onclick = () => send('colors',{colors:{accent,background,panel}});
  return button;
 }));
 byId('lookSwitches').replaceChildren();
 for (const name of ['tint','left','compact']) {
  const line = add(byId('lookSwitches'),'label');
  add(line,'span',{textContent:w[name]});
  const box = add(line,'input',{type:'checkbox',checked:options[name]});
  box.onchange = () => send('options',{options:{...current,[name]:box.checked}});
 }
}

export function renderOptions({options,prefs,update,version,settings,language,byId,send,label}) {
 const w = words[language], html = document.documentElement;
 current = options;
 html.toggleAttribute('data-left',options.left);
 html.toggleAttribute('data-compact',options.compact);
 html.dataset.font = options.font;
 html.dataset.backdrop = options.backdrop;
 html.style.setProperty('--r',options.radius + 'px');
 for (const part of parts) byId(part).toggleAttribute('data-off',!options.shown.includes(part));
 byId('startTitle').textContent = options.title;
 drawLinks({options,w,byId,send,label});
 drawScenery({options,prefs,byId});
 drawLook({options,prefs,language,w,byId,send,label});
 const {stage} = update, text = w.stages[stage] + (update.version ? ' ' + update.version : '');
 const act = () => send(stage === 'ready' ? 'restart' : 'update');
 const busy = stage === 'checking' || stage === 'downloading';
 const badge = byId('update');
 badge.hidden = !['available','downloading','ready'].includes(stage);
 badge.textContent = text;
 label(badge,text);
 badge.disabled = busy;
 badge.onclick = act;
 if (!settings) { built = undefined; return; }
 if (built !== language) {
  const heads = build(byId('custom'),w,language,send);
  byId('startHeading').textContent = w.startHeading;
  // The list of sections beside the settings.
  byId('sections').replaceChildren(...[byId('themeHeading'),...heads,byId('startHeading')].map(head => {
   const button = document.createElement('button');
   button.textContent = head.textContent;
   button.onclick = () => head.parentNode.scrollIntoView({behavior:'smooth',block:'start'});
   return button;
  }));
  built = language;
 }
 for (const apply of sync) apply(options);
 byId('version').textContent = w.version + ' ' + version;
 const check = byId('checkUpdate');
 check.textContent = text;
 check.disabled = busy;
 check.onclick = act;
}
