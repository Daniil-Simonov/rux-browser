// The list of extensions. Installing always ends with a question from Rust.
import { icon } from './icons.js';
const words = {
 ru:{value:'Ссылка на расширение из магазина Chrome или Edge',install:'Установить',hint:'Откройте страницу расширения в магазине и нажмите «Установить в Rux» или вставьте сюда её адрес. Можно взять и расширение с компьютера.',
  chrome:'Магазин Chrome',edge:'Магазин Edge',folder:'Из папки',file:'Из файла CRX или ZIP',busy:'Устанавливаю…',empty:'Расширений пока нет',open:'Открыть',options:'Настройки',remove:'Удалить',confirm:'Удалить? Нажмите ещё раз',enable:'Включить расширение',lost:'Не загружено',
  note:'Движок WebView2 поддерживает не всё. Блокировщики, тёмные темы и правка страниц обычно работают. Расширениям с боковой панелью и вкладкам разработчика места пока нет.',
  extensionSource:'Нужна ссылка из магазина Chrome или Edge либо полный путь к папке или файлу.',extensionNetwork:'Не удалось скачать расширение. Проверьте соединение и адрес.',extensionPackage:'Файл расширения повреждён или это не то расширение.',
  extensionManifest:'В папке нет правильного файла manifest.json.',extensionLarge:'Расширение слишком большое.',extensionFiles:'Не удалось прочитать или записать файлы расширения.',extensionEngine:'WebView2 не принял это расширение. Возможно, оно старого формата.'},
 en:{value:'Address of an extension in the Chrome or Edge store',install:'Install',hint:'Open the page of an extension in the store and press “Add to Rux”, or paste its address here. An extension from this computer works too.',
  chrome:'Chrome store',edge:'Edge store',folder:'From a folder',file:'From a CRX or ZIP file',busy:'Installing…',empty:'No extensions yet',open:'Open',options:'Options',remove:'Remove',confirm:'Remove? Press again',enable:'Turn the extension on',lost:'Not loaded',
  note:'WebView2 does not support everything. Blockers, dark themes and page tools usually work. There is no place yet for side panels and developer tools pages.',
  extensionSource:'Enter an address from the Chrome or Edge store, or a full path to a folder or a file.',extensionNetwork:'Could not download the extension. Check the connection and the address.',extensionPackage:'The file is damaged or belongs to another extension.',
  extensionManifest:'The folder has no valid manifest.json.',extensionLarge:'The extension is too large.',extensionFiles:'Could not read or write the files of the extension.',extensionEngine:'WebView2 did not accept this extension. It may use an old format.'}
};

/** The address when it is the page of one extension in a store. */
export function storeItem(address) {
 try {
  const url = new URL(address), store = /^https:\/\/(chromewebstore\.google\.com\/detail\/|microsoftedge\.microsoft\.com\/addons\/detail\/)/;
  return store.test(url.href) && url.pathname.split('/').some(part => /^[a-p]{32}$/.test(part)) ? url.origin + url.pathname : null;
 } catch { return null; }
}

function add(parent, tag, props = {}, ...nodes) {
 const node = document.createElement(tag);
 Object.assign(node,props);
 node.append(...nodes);
 parent.append(node);
 return node;
}
let signature = '', confirming = null;
export function renderExtensions({data,language,send,byId,label}) {
 const root = byId('extensionPanel'), w = words[language];
 root.hidden = !data;
 if (!data) { signature = ''; confirming = null; root.replaceChildren(); return; }
 const next = JSON.stringify([language,data,confirming]);
 if (next === signature) return;
 signature = next;
 const redraw = () => renderExtensions({data,language,send,byId,label});
 const act = action => send('extension',{action}), typed = byId('extensionValue')?.value ?? '';
 root.replaceChildren();
 const box = add(root,'div',{className:'card add'});
 add(box,'p',{textContent:w.hint});
 const form = add(box,'form'), field = add(form,'input',{id:'extensionValue',type:'text',value:data.busy || data.error ? typed : '',placeholder:w.value,maxLength:2000,spellcheck:false,autocomplete:'off'});
 label(field,w.value);
 add(form,'button',{id:'extensionInstall',className:'primary',textContent:data.busy ? w.busy : w.install,disabled:data.busy});
 form.onsubmit = e => { e.preventDefault(); if (field.value.trim()) act({kind:'add',value:field.value}); };
 const actions = add(box,'div',{className:'editActions'});
 for (const [name,url] of [['chrome','https://chromewebstore.google.com/category/extensions'],['edge','https://microsoftedge.microsoft.com/addons']]) add(actions,'button',{type:'button',textContent:w[name],onclick:() => send('openNew',{value:url})});
 for (const what of ['folder','file']) add(actions,'button',{type:'button',textContent:w[what],disabled:data.busy,onclick:() => act({kind:'pick',what})});
 add(box,'p',{id:'extensionStatus',textContent:data.error ? w[data.error] : ''}).setAttribute('role','status');
 for (const item of data.items) {
  const row = add(root,'div',{className:'item'});
  row.dataset.id = item.id;
  if (item.icon) add(row,'img',{src:item.icon,alt:''}); else add(row,'span',{className:'badge'},icon('puzzle'));
  const text = add(row,'div',{className:'words'});
  add(text,'strong',{textContent:item.name + ' '});
  add(text,'small',{textContent:item.version + (item.enabled === null ? ' · ' + w.lost : '')});
  add(text,'small',{textContent:item.description});
  if (item.popup && item.enabled) add(row,'button',{className:'openPopup',textContent:w.open,onclick:() => act({kind:'open',id:item.id,page:'popup'})});
  if (item.options && item.enabled) add(row,'button',{className:'openOptions',textContent:w.options,onclick:() => act({kind:'open',id:item.id,page:'options'})});
  const remove = add(row,'button',{className:'removeItem',disabled:data.busy,textContent:confirming === item.id ? w.confirm : w.remove});
  remove.toggleAttribute('data-confirm',confirming === item.id);
  remove.onclick = () => { if (confirming === item.id) { confirming = null; act({kind:'remove',id:item.id}); } else { confirming = item.id; redraw(); } };
  const on = add(row,'input',{type:'checkbox',checked:item.enabled === true,disabled:item.enabled === null});
  label(on,w.enable + ' · ' + item.name);
  on.onchange = () => act({kind:'enable',id:item.id,enabled:on.checked});
 }
 if (!data.items.length) add(root,'p',{className:'empty',textContent:w.empty});
 add(root,'p',{className:'empty note',textContent:w.note});
}
