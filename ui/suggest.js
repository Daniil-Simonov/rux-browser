// Suggestions below an address field. The list itself is drawn by popup.js above the page.
import { readable } from './icons.js';
const words = {
 ru:{search:'Поиск',go:'Открыть сайт',tab:'Перейти на вкладку',history:'История',bookmarks:'Закладка'},
 en:{search:'Search with',go:'Open website',tab:'Switch to tab',history:'History',bookmarks:'Bookmark'}
};
const LIMIT = 8;

/** Does the text look like an address? Rust makes the final decision. */
export function isAddress(text) {
 if (/^https?:\/\/\S+$/i.test(text)) return true;
 return !/\s/.test(text) && (/^(localhost|\d+(\.\d+){3}|\[[\da-f:]+\])(:\d+)?([/?#]|$)/i.test(text) || /^[^/?#@:]+\.[a-zа-яё][^/?#@:\s]+(:\d+)?([/?#]|$)/i.test(text));
}

/** Rows for a query: what Enter does, open tabs, then bookmarks and history. */
export function suggestions({query, found, tabs, active, engine, language}) {
 const text = query.trim(), w = words[language], seen = new Set();
 if (!text) return [];
 const rows = [{kind:isAddress(text) ? 'go' : 'search',title:text,detail:isAddress(text) ? w.go : (language === 'ru' ? w.search + ' в ' : w.search + ' ') + engine,url:''}];
 const lower = text.toLowerCase();
 for (const tab of tabs) {
  if (rows.length > 3) break;
  if (tab.id === active || !tab.url || !(tab.title + ' ' + tab.url).toLowerCase().includes(lower)) continue;
  rows.push({kind:'tab',title:tab.title || tab.url,detail:w.tab,url:tab.url,tab:tab.id});
  seen.add(tab.url);
 }
 for (const entry of [...found].sort((a,b) => (b.list === 'bookmarks') - (a.list === 'bookmarks'))) {
  if (rows.length === LIMIT) break;
  if (seen.has(entry.url)) continue;
  seen.add(entry.url);
  rows.push({kind:entry.list,title:entry.title || entry.url,detail:readable(entry.url).replace(/^https?:\/\/(www\.)?/,''),url:entry.url});
 }
 return rows;
}

let live = null;
/** `open(value)` starts the address or search, `context()` gives tabs and the language. */
export function attach({field, anchor, send, context, open}) {
 const own = {}, box = () => anchor.getBoundingClientRect();
 let rows = [], chosen = -1, typed = '', timer;
 const show = () => {
  const place = box();
  send('suggest',{x:place.x,y:place.bottom + 6,width:place.width,selected:chosen < 0 ? null : chosen,
   rows:rows.map(({kind,title,detail,url}) => ({kind,title:title.slice(0,300),detail:detail.slice(0,300),url:url.slice(0,2000)}))});
 };
 own.hide = () => { clearTimeout(timer); if (live !== own) return; live = null; rows = []; chosen = -1; send('suggest',{x:0,y:0,width:0,rows:[],selected:null}); };
 own.found = ({query,rows:found}) => { if (query !== typed) return; const keep = rows[chosen]?.url; rows = suggestions({query,found:found || [],...context()}); chosen = keep ? rows.findIndex(r => r.url === keep) : -1; if (rows.length) show(); };
 own.pick = index => {
  const row = rows[index];
  if (!row) return;
  own.hide();
  if (row.tab) send('select',{id:row.tab}); else open(row.url || row.title);
 };
 field.addEventListener('input',() => {
  typed = field.value;
  if (!typed.trim() || typed.length > 160) { own.hide(); return; }
  live = own;
  chosen = -1;
  clearTimeout(timer);
  timer = setTimeout(() => send('find',{query:typed}),60);
 });
 field.addEventListener('keydown',e => {
  if (e.isComposing || live !== own || !rows.length) return;
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
   e.preventDefault();
   chosen = (chosen + (e.key === 'ArrowDown' ? 1 : -1) + rows.length + 1) % (rows.length + 1);
   if (chosen === rows.length) chosen = -1;
   show();
  } else if (e.key === 'Enter' && chosen >= 0) { e.preventDefault(); e.stopPropagation(); own.pick(chosen); }
  else if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); own.hide(); }
 });
 // A click on the list takes the focus first and is reported a moment later.
 field.addEventListener('blur',() => setTimeout(own.hide,220));
 field.form?.addEventListener('submit',own.hide);
 return own;
}
export function listen() {
 window.addressMatches = data => live?.found(data);
 window.pickSuggestion = index => live?.pick(index);
}
