import { icon, iconVersion, setIcon, siteIcon } from './icons.js';
import { backdropOf, drawScene, scenes } from './scenes.js';
import { colorsOf, isDark, paint, paletteOf, scheme } from './themes.js';
// Look, passwords, translation and updates. Every change is saved at once.
const words = {
 ru:{look:'Внешний вид',presets:'Готовые наборы цветов',left:'Вкладки слева столбиком',compact:'Компактная панель',size:'Размер интерфейса',radius:'Скругление углов',
  font:'Шрифт',fonts:{system:'Обычный',rounded:'Мягкий',serif:'С засечками',mono:'Моноширинный'},backdrop:'Фон новой вкладки',backdrops:{dusk:'Закат в горах',aurora:'Северное сияние',forest:'Туманный лес',sakura:'Сакура',lighthouse:'Маяк',winter:'Зимняя ночь',city:'Ночной город',dunes:'Дюны',own:'Своё фото или видео',glow:'Свечение',plain:'Без рисунка',dots:'Точки',grid:'Сетка',lines:'Полосы'},
  tint:'Цвета окна под обои',lookTitle:'Оформление',sceneHeading:'Обои',allSettings:'Все настройки',customize:'Оформление',addLink:'Добавить',linkName:'Название',linkUrl:'Адрес сайта',removeLink:'Убрать ссылку',cancel:'Отменить',startHeading:'Поиск и запуск',
  photoPick:'Фото, GIF или видео…',photoDrop:'Удалить',photoBad:'Не получилось открыть файл. Подойдут картинки JPG, PNG, WEBP, AVIF, GIF и BMP до 30 МБ и видео MP4 (H.264) и WEBM до 300 МБ.',daily:'Новые обои каждый день',dim:'Приглушить обои',blur:'Размыть обои',bright:'Яркость',vivid:'Насыщенность',filter:'Фильтр',filters:{none:'Без фильтра',mono:'Чёрно-белый',sepia:'Сепия',warm:'Тёплый',cold:'Холодный',film:'Плёнка'},
  fit:'Как показывать',fits:{cover:'Заполнить окно',contain:'Целиком',fill:'Растянуть'},closer:'Приблизить',focusX:'Сдвиг по ширине',focusY:'Сдвиг по высоте',flip:'Отразить зеркально',motion:'Движение',speed:'Скорость видео',
  oneColor:'Свой цвет',dark:'Тёмная',lightMode:'Светлая',windowHeading:'Окно и вкладки',startLook:'Новая вкладка',tabs:'Форма вкладок',tabShapes:{joined:'Как в Chrome',pill:'Отдельные плашки',line:'С подчёркиванием'},sideWidth:'Ширина вкладок слева',
  logo:'Логотип и надпись',place:'Положение поиска',places:{high:'Выше',middle:'Посередине',low:'Ниже'},searchWidth:'Ширина поиска',tiles:'Размер плиток',tileSizes:{small:'Маленькие',medium:'Средние',large:'Большие'},clock:'Часы',clocks:{corner:'В углу',center:'Крупно по центру'},seconds:'Секунды на часах',
  title:'Надпись на новой вкладке',links:'Быстрые ссылки',linksHint:'Одна ссылка в строке: название | адрес. До 12 ссылок.',saveLinks:'Сохранить ссылки',badLinks:'Не сохранено. Проверьте строку',savedLinks:'Сохранено',
  buttons:'Дополнительные кнопки на панели',parts:{spaces:'Рабочие пространства',split:'Rux Split',groups:'Группы вкладок',pin:'Закрепление',bookmark:'Закладка',translate:'Перевод',theme:'Тема',language:'Язык'},
  reset:'Вернуть обычный вид',pages:'Страницы',pageZoom:'Масштаб новых страниц',sleep:'Усыплять фоновые вкладки',never:'Никогда',minutes:'мин',
  rightsTitle:'Разрешения сайтов',
  blockTitle:'Блокировка рекламы',blocking:'Блокировать рекламу и слежку',blockHint:'Число заблокированного видно на щите в адресной строке. Там же блокировку можно выключить для одного сайта.',loadLists:'Обновить списки',
  passwordsTitle:'Пароли',passwords:'Предлагать сохранить пароль и подставлять его',passwordsHint:'Пароли хранятся в профиле Rux на этом компьютере, зашифрованы для вашей учётной записи Windows. Посмотреть их списком в Rux нельзя.',
  clear:'Удалить все пароли',clearConfirm:'Удалить без возврата? Нажмите ещё раз',cleared:'Сохранённые пароли удалены',notCleared:'Не удалось удалить пароли',
  translateTitle:'Перевод',translate:'Переводить на язык',translateHint:'Переводит Google: ему передаётся адрес страницы или выделенный текст. Не переводите личное.',
  updateTitle:'Обновления',updates:'Проверять обновления автоматически',version:'Версия',
  stages:{idle:'Проверить обновления',checking:'Проверяю…',latest:'Установлена последняя версия',available:'Обновить до',downloading:'Скачиваю',ready:'Перезапустить и обновить до',unreachable:'Страница обновлений недоступна. Повторить',failed:'Не удалось обновить. Повторить'}},
 en:{look:'Appearance',presets:'Color sets',left:'Tabs in a column on the left',compact:'Compact toolbar',size:'Interface size',radius:'Corner radius',
  font:'Font',fonts:{system:'Default',rounded:'Soft',serif:'Serif',mono:'Monospace'},backdrop:'New tab background',backdrops:{dusk:'Mountain dusk',aurora:'Northern lights',forest:'Misty forest',sakura:'Sakura',lighthouse:'Lighthouse',winter:'Winter night',city:'Night city',dunes:'Dunes',own:'My photo or video',glow:'Glow',plain:'Plain',dots:'Dots',grid:'Grid',lines:'Lines'},
  tint:'Window colors match the wallpaper',lookTitle:'Look',sceneHeading:'Wallpaper',allSettings:'All settings',customize:'Customize',addLink:'Add',linkName:'Name',linkUrl:'Website address',removeLink:'Remove link',cancel:'Cancel',startHeading:'Search and startup',
  photoPick:'Photo, GIF or video…',photoDrop:'Delete',photoBad:'Could not open the file. Pictures JPG, PNG, WEBP, AVIF, GIF and BMP up to 30 MB and videos MP4 (H.264) and WEBM up to 300 MB will do.',daily:'New wallpaper every day',dim:'Dim the wallpaper',blur:'Blur the wallpaper',bright:'Brightness',vivid:'Saturation',filter:'Filter',filters:{none:'No filter',mono:'Black and white',sepia:'Sepia',warm:'Warm',cold:'Cold',film:'Film'},
  fit:'How to show',fits:{cover:'Fill the window',contain:'Whole picture',fill:'Stretch'},closer:'Zoom in',focusX:'Horizontal position',focusY:'Vertical position',flip:'Mirror',motion:'Motion',speed:'Video speed',
  oneColor:'My color',dark:'Dark',lightMode:'Light',windowHeading:'Window and tabs',startLook:'New tab',tabs:'Tab shape',tabShapes:{joined:'Joined, like Chrome',pill:'Separate pills',line:'Underlined'},sideWidth:'Width of the tab column',
  logo:'Logo and heading',place:'Search position',places:{high:'Higher',middle:'Middle',low:'Lower'},searchWidth:'Search width',tiles:'Tile size',tileSizes:{small:'Small',medium:'Medium',large:'Large'},clock:'Clock',clocks:{corner:'In the corner',center:'Large in the center'},seconds:'Show seconds',
  title:'New tab heading',links:'Quick links',linksHint:'One link per line: name | address. Up to 12 links.',saveLinks:'Save links',badLinks:'Not saved. Check the line',savedLinks:'Saved',
  buttons:'Extra toolbar buttons',parts:{spaces:'Workspaces',split:'Rux Split',groups:'Tab groups',pin:'Pin',bookmark:'Bookmark',translate:'Translate',theme:'Theme',language:'Language'},
  reset:'Restore the default look',pages:'Pages',pageZoom:'Zoom of new pages',sleep:'Put background tabs to sleep',never:'Never',minutes:'min',
  rightsTitle:'Site permissions',
  blockTitle:'Ad blocking',blocking:'Block ads and tracking',blockHint:'The shield in the address bar shows how much was blocked. It also turns blocking off for a single site.',loadLists:'Update lists',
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
export const looks = {left:false,compact:false,size:100,radius:10,font:'system',backdrop:'dusk',tint:true,shown:['bookmark','translate'],title:'Rux',
 daily:false,dim:0,blur:0,bright:100,vivid:100,filter:'none',fit:'cover',closer:100,focusX:50,focusY:50,flip:false,motion:true,speed:100,tabs:'joined',sideWidth:240,logo:true,place:'middle',searchWidth:680,tiles:'medium',clock:'corner',seconds:false};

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
export function saveOptions(change, send) {
 // Choosing a wallpaper by hand ends the daily change; without a photo there is nothing to show yet.
 if (change.backdrop === 'own' && !current.photo) { send('photo',{remove:false}); return; }
 send('options',{options:{...current,...(change.backdrop && {daily:false}),...change}});
}

/** Rows with one setting each, for the settings and for the panel on the new tab. */
function controls({card,sync,save,id}) {
 const row = text => { const line = add(card(),'label'); add(line,'span',{textContent:text}); return line; };
 const named = (node, key) => { if (id) node.id = id(key); node.dataset.option = key; return node; };
 return {
  row,
  check(key, text) { const box = named(add(row(text),'input',{type:'checkbox'}),key); box.onchange = () => save({[key]:box.checked}); sync.push(o => { box.checked = o[key]; }); },
  range(key, text, min, max, step, unit) {
   const line = row(text), out = add(line,'output'), bar = named(add(line,'input',{type:'range',min,max,step}),key);
   bar.oninput = () => { out.textContent = bar.value + unit; if (previews[key]) document.documentElement.style.setProperty('--' + key,previews[key](Number(bar.value))); applyLens({...current,backdrop:backdropOf(current),[key]:Number(bar.value)}); };
   bar.onchange = () => save({[key]:Number(bar.value)});
   sync.push(o => { bar.value = o[key]; out.textContent = o[key] + unit; });
  },
  choice(key, text, values, number) {
   const list = named(add(row(text),'select'),key);
   for (const [value,name] of values) list.append(new Option(name,value));
   list.onchange = () => { save({[key]:number ? Number(list.value) : list.value}); list.value = String(current[key]); };
   sync.push(o => { list.value = String(o[key]); });
  },
  /** Rows that make sense only for some wallpapers. */
  only(test, fill) {
   const from = card().children.length;
   fill();
   const lines = [...card().children].slice(from);
   sync.push(o => { for (const line of lines) line.hidden = !test(o); });
  }
 };
}
// Shown while the slider is still moving.
const previews = {radius:v => v + 'px',dim:v => v / 100,searchWidth:v => v + 'px'};
const filters = {none:'',mono:'grayscale(1)',sepia:'sepia(.8)',warm:'sepia(.3) saturate(1.4)',cold:'saturate(.8) hue-rotate(14deg)',film:'contrast(1.15) sepia(.25) brightness(.95)'};
/** How the wallpaper looks: filters for any of them, the framing only for the user's own. */
export function lens(o) {
 const own = o.backdrop === 'own', zoom = (own ? o.closer / 100 : 1) * (o.blur ? 1.12 : 1), flip = own && o.flip;
 return {
  filter:[o.bright === 100 ? '' : `brightness(${o.bright / 100})`,o.vivid === 100 ? '' : `saturate(${o.vivid / 100})`,filters[o.filter],o.blur ? `blur(${o.blur}px)` : ''].filter(Boolean).join(' ') || 'none',
  transform:zoom === 1 && !flip ? 'none' : `scale(${flip ? -zoom : zoom},${zoom})`,
  fit:own ? o.fit : 'cover',
  point:own ? `${o.focusX}% ${o.focusY}%` : '50% 50%'
 };
}
function applyLens(options) {
 for (const [key,value] of Object.entries(lens(options))) document.documentElement.style.setProperty('--lens-' + key,value);
 const video = document.querySelector('#scene video');
 if (video) video.playbackRate = options.speed / 100;
}
function windowControls({check,range,choice},w) {
 check('left',w.left);
 check('compact',w.compact);
 choice('tabs',w.tabs,Object.entries(w.tabShapes));
 range('sideWidth',w.sideWidth,180,400,10,' px');
 range('radius',w.radius,0,20,1,' px');
}
function sceneControls({check,range,choice,only},w) {
 const own = o => backdropOf(o) === 'own';
 only(own,() => {
  choice('fit',w.fit,Object.entries(w.fits));
  range('closer',w.closer,100,300,5,'%');
  range('focusX',w.focusX,0,100,1,'%');
  range('focusY',w.focusY,0,100,1,'%');
  check('flip',w.flip);
 });
 only(o => own(o) && o.media !== 'still',() => check('motion',w.motion));
 only(o => own(o) && o.media === 'video',() => range('speed',w.speed,25,200,5,'%'));
 choice('filter',w.filter,Object.entries(w.filters));
 range('bright',w.bright,30,170,5,'%');
 range('vivid',w.vivid,0,200,5,'%');
 check('daily',w.daily);
 check('tint',w.tint);
 range('dim',w.dim,0,80,5,'%');
 range('blur',w.blur,0,40,2,' px');
}
function startControls({check,range,choice},w) {
 check('logo',w.logo);
 choice('place',w.place,Object.entries(w.places));
 range('searchWidth',w.searchWidth,480,1000,20,' px');
 choice('tiles',w.tiles,Object.entries(w.tileSizes));
 choice('clock',w.clock,Object.entries(w.clocks));
 check('seconds',w.seconds);
}
function build(root, w, language, send) {
 sync = [];
 root.replaceChildren();
 let card, heads = [];
 const save = change => saveOptions(change,send);
 const {row,check,range,choice,only} = controls({card:() => card,sync,save,id:key => 'opt-' + key});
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
 range('size',w.size,80,150,5,'%');
 choice('font',w.font,Object.entries(w.fonts));
 windowControls({check,range,choice},w);

 heading(w.startLook);
 choice('backdrop',w.backdrop,Object.entries(w.backdrops));
 sceneControls({check,range,choice,only},w);
 startControls({check,range,choice},w);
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

 heading(w.blockTitle);
 check('blocking',w.blocking);
 add(card,'p',{textContent:w.blockHint});
 add(card,'p',{id:'listState'}).setAttribute('role','status');
 add(add(card,'div',{className:'editActions'}),'button',{type:'button',id:'loadLists',textContent:w.loadLists}).onclick = () => send('guardLists');
 add(card,'div',{id:'unblocked'});

 heading(w.rightsTitle);
 add(card,'div',{id:'rights'});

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
 if ((scenes[name] || name === 'own') && (prefs.colors || prefs.theme !== 'system')) send('setTheme',{theme:'system'});
 saveOptions({backdrop:name,tint:true},send);
}

let drawn, broken;
const photo = options => '/wallpaper?' + options.photo;
/** The user's own wallpaper: a picture, its first frame when motion is off, or a video. */
function drawPhoto(options, send) {
 const video = options.media === 'video', picture = document.createElement(video ? 'video' : 'img');
 const ready = () => {
  broken = undefined;
  if (!video && options.media === 'moving' && !options.motion) {
   const still = document.createElement('canvas');
   still.width = picture.naturalWidth; still.height = picture.naturalHeight;
   still.getContext('2d').drawImage(picture,0,0);
   picture.replaceWith(still);
  }
  if (current.palette || current.photo !== options.photo) return;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 48;
  const area = canvas.getContext('2d',{willReadFrequently:true});
  area.drawImage(picture,0,0,48,48);
  send('options',{options:{...current,palette:paletteOf(area.getImageData(0,0,48,48).data)}});
 };
 if (video) {
  Object.assign(picture,{muted:true,loop:true,playsInline:true,disablePictureInPicture:true,preload:'auto'});
  picture.onloadeddata = () => { ready(); applyLens({...current,backdrop:'own'}); playScene(); };
 } else { picture.alt = ''; picture.onload = ready; }
 // The header was right but the file is damaged, or the video is of an unknown kind.
 picture.onerror = () => { broken = options.photo; lookKey = null; window.redraw?.(); };
 picture.src = photo(options);
 return picture;
}
let resting = false;
/** A video works only while somebody can see it. */
function playScene() {
 const video = document.querySelector('#scene video');
 if (!video) return;
 const run = current.motion && !resting && !document.hidden && !document.getElementById('home').hidden;
 if (run && video.paused) video.play().catch(() => {}); else if (!run) video.pause();
}
if (globalThis.window) {
 window.restScene = rest => { resting = rest; playScene(); };
 document.addEventListener?.('visibilitychange',playScene);
}
function drawScenery({options,send}) {
 const html = document.documentElement, name = backdropOf(options), scene = scenes[name], own = name === 'own';
 const day = own ? !!options.palette && !isDark(options.palette.background) : !!scene?.light;
 html.toggleAttribute('data-scene',!!scene || own);
 html.toggleAttribute('data-day',day);
 applyLens({...options,backdrop:name});
 playScene();
 if (scene || own) html.style.setProperty('--on-scene',day ? '#2b2119' : '#f6f8fb'); else html.style.removeProperty('--on-scene');
 const place = document.getElementById('scene'), key = own ? photo(options) + (options.media === 'moving' && options.motion) : name;
 // Drawn once the start page is really on screen: most tabs never show it.
 if (drawn === key || document.getElementById('home').hidden) return;
 drawn = key;
 place.replaceChildren(...(own ? [drawPhoto(options,send)] : scene ? [drawScene(name)] : []));
}

export function moveItem(list, from, to) {
 const next = list.slice();
 next.splice(to,0,...next.splice(from,1));
 return next;
}
let dragged;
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
  // Tiles change places by dragging.
  box.draggable = true;
  box.ondragstart = e => { dragged = index; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain',link.name); };
  box.ondragend = () => { dragged = undefined; };
  box.ondragover = e => { if (dragged !== undefined) { e.preventDefault(); box.toggleAttribute('data-over',dragged !== index); } };
  box.ondragleave = () => box.removeAttribute('data-over');
  box.ondrop = e => { e.preventDefault(); box.removeAttribute('data-over'); if (dragged !== undefined && dragged !== index) save(moveItem(current.links,dragged,index)); dragged = undefined; };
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

let look = false, lookKey, lookSync = [], lookWords;
/** The panel on the start page: wallpapers, colors and the most used switches. */
function drawLook({options,photoError,prefs,language,w,byId,send,label}) {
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
 const key = JSON.stringify([language,options,prefs,photoError]);
 if (!look || key === lookKey) return;
 lookKey = key;
 setIcon(byId('lookClose'),'close');
 label(byId('lookClose'),w.cancel);
 for (const name of ['lookTitle','sceneHeading','allSettings','windowHeading','startLook','photoDrop']) byId(name).textContent = w[name];
 byId('setHeading').textContent = w.presets;
 byId('allSettings').onclick = () => send('settings');
 const list = byId('scenes');
 const drawnFor = language + options.photo;
 if (list.dataset.key !== drawnFor) {
  list.dataset.key = drawnFor;
  list.replaceChildren(...[...Object.keys(scenes),...(options.photo ? ['own'] : []),'glow','plain'].map(name => {
   const button = document.createElement('button');
   button.dataset.scene = name;
   if (scenes[name]) button.append(drawScene(name)); else if (name === 'own') add(button,options.media === 'video' ? 'video' : 'img',{src:photo(options),alt:'',muted:true}); else button.className = 'flat';
   add(button,'span',{textContent:w.backdrops[name]});
   return button;
  }));
 }
 for (const button of list.children) {
  button.setAttribute('aria-pressed',String(button.dataset.scene === backdropOf(options)));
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
 byId('photoPick').textContent = w.photoPick;
 byId('photoPick').onclick = () => send('photo',{remove:false});
 byId('photoDrop').hidden = !options.photo;
 byId('photoDrop').onclick = () => send('photo',{remove:true});
 byId('photoStatus').textContent = photoError || (options.photo && broken === options.photo) ? w.photoBad : '';
 const colors = colorsOf(prefs,options), color = byId('tintColor');
 const shown = colors || {accent:getComputedStyle(document.documentElement).getPropertyValue('--accent').trim(),panel:getComputedStyle(document.documentElement).getPropertyValue('--surface').trim()};
 const dark = isDark(shown.panel);
 byId('tintLabel').textContent = w.oneColor;
 color.value = shown.accent;
 color.oninput = () => paint(scheme(color.value,dark));
 color.onchange = () => send('colors',{colors:scheme(color.value,dark)});
 for (const [id,text,mode] of [['tintDark',w.dark,true],['tintLight',w.lightMode,false]]) {
  byId(id).textContent = text;
  byId(id).setAttribute('aria-pressed',String(dark === mode));
  byId(id).onclick = () => send('colors',{colors:scheme(color.value,mode)});
 }
 // Built once: a slider must not disappear under the pointer.
 if (lookWords !== language) {
  lookWords = language;
  lookSync = [];
  for (const [id,fill] of [['sceneSwitches',sceneControls],['lookSwitches',windowControls],['startSwitches',startControls]]) {
   const card = byId(id);
   card.replaceChildren();
   fill(controls({card:() => card,sync:lookSync,save:change => saveOptions(change,send)}),w);
  }
 }
 for (const apply of lookSync) apply(options);
}

export function renderOptions({options,photoError,prefs,update,version,settings,language,byId,send,label}) {
 const w = words[language], html = document.documentElement;
 current = options;
 html.toggleAttribute('data-left',options.left);
 html.toggleAttribute('data-compact',options.compact);
 html.dataset.font = options.font;
 html.dataset.backdrop = backdropOf(options);
 for (const key of ['tabs','place','tiles','clock']) html.dataset[key] = options[key];
 html.toggleAttribute('data-nologo',!options.logo);
 for (const [key,value] of Object.entries(previews)) html.style.setProperty('--' + key,value(options[key]));
 html.style.setProperty('--side',options.sideWidth + 'px');
 if (html.hasAttribute('data-seconds') !== options.seconds) { html.toggleAttribute('data-seconds',options.seconds); window.updateClock?.(); }
 for (const part of parts) byId(part).toggleAttribute('data-off',!options.shown.includes(part));
 byId('startTitle').textContent = options.title;
 drawLinks({options,w,byId,send,label});
 drawScenery({options,send});
 drawLook({options,photoError,prefs,language,w,byId,send,label});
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
