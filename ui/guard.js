import { setIcon } from './icons.js';
// The shield in the address bar, its line under the toolbar and the filter lists in the settings.
const words = {
 ru:{title:'Блокировка рекламы',stopped:n => 'Заблокировано: ' + n,off:'Блокировка на этом сайте выключена',on:'Реклама и слежка блокируются.',
  quiet:'Здесь пока нечего блокировать.',hint:'Если сайт работает неправильно, выключите блокировку для него.',turnOff:'Выключить на этом сайте',turnOn:'Включить на этом сайте',allOff:'Выключить везде',allOn:'Включить блокировку',everywhere:'Блокировка рекламы выключена на всех сайтах',close:'Скрыть',
  busy:'Загружаю списки рекламы…',never:'Списки ещё не загружены, поэтому реклама пока не блокируется.',date:d => 'Списки обновлены ' + d + '.',failed:'Не все списки удалось загрузить. Rux попробует ещё раз через час.'},
 en:{title:'Ad blocking',stopped:n => 'Blocked: ' + n,off:'Blocking is off on this site',on:'Ads and tracking are blocked.',
  quiet:'Nothing to block here yet.',hint:'If the site does not work properly, turn blocking off for it.',turnOff:'Turn off on this site',turnOn:'Turn on on this site',allOff:'Turn off everywhere',allOn:'Turn blocking on',everywhere:'Ad blocking is off on all sites',close:'Hide',
  busy:'Loading the filter lists…',never:'The lists are not loaded yet, so ads are not blocked.',date:d => 'Lists updated ' + d + '.',failed:'Some lists could not be loaded. Rux tries again in an hour.'}
};
export const badge = count => count > 999 ? '999+' : String(count || '');

let last;
/** Called on its own while a page loads, without drawing the whole panel. */
export function countBlocked(count) {
 if (!last?.shield) return;
 last.shield.count = count;
 renderShield(last);
}
export function renderShield(view) {
 last = view;
 const {shield,language,send,byId,label} = view, w = words[language], button = byId('shield'), line = byId('shieldLine');
 button.hidden = !shield;
 line.hidden = !shield?.open;
 if (!shield) return;
 const {site,all,count,open} = shield, off = shield.off || all, state = all ? w.everywhere : off ? w.off : count ? w.stopped(count) : w.quiet;
 setIcon(byId('shieldIcon'),off ? 'shieldOff' : 'shield');
 byId('shieldCount').textContent = off ? '' : badge(count);
 label(button,w.title + '. ' + state);
 button.setAttribute('aria-expanded',String(open));
 button.onclick = () => send('guard');
 if (!open) return;
 byId('shieldSite').textContent = site;
 byId('shieldText').textContent = state + (off ? '.' : count ? '. ' + w.hint : '');
 line.title = site + ' ' + byId('shieldText').textContent;
 byId('shieldSwitch').hidden = all;
 byId('shieldAll').textContent = all ? w.allOn : w.allOff;
 byId('shieldAll').onclick = () => send('guardAll');
 byId('shieldSwitch').textContent = off ? w.turnOn : w.turnOff;
 byId('shieldSwitch').onclick = () => send('guardSite');
 label(byId('shieldClose'),w.close);
 byId('shieldClose').onclick = () => send('guard');
}

export function listText({busy,failed,updated},language) {
 const w = words[language];
 if (busy) return w.busy;
 const date = updated && new Date(updated * 1000).toLocaleDateString(language,{day:'numeric',month:'long',year:'numeric'});
 return [date ? w.date(date) : w.never,failed && w.failed].filter(Boolean).join(' ');
}
/** Sites without blocking, each with a button that turns it on again. */
export function renderLists({lists,options,language,save,byId}) {
 const text = byId('listState'), load = byId('loadLists'), sites = byId('unblocked');
 if (!text) return;
 text.textContent = options.blocking ? listText(lists,language) : '';
 load.disabled = lists.busy || !options.blocking;
 const key = JSON.stringify(options.unblocked);
 if (sites.dataset.key === key) return;
 sites.dataset.key = key;
 sites.replaceChildren(...options.unblocked.map(site => {
  const row = document.createElement('div'), name = document.createElement('strong'), button = document.createElement('button');
  row.className = 'right';
  name.className = 'words';
  name.textContent = site;
  button.type = 'button';
  button.textContent = words[language].turnOn;
  button.onclick = () => save({unblocked:options.unblocked.filter(other => other !== site)});
  row.append(name,button);
  return row;
 }));
}
