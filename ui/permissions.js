import { host, icon, setIcon, siteIcon } from './icons.js';
// The question of a site under the toolbar and the list of remembered answers in the settings.
const words = {
 ru:{asks:'хочет получить доступ:',and:' и ',allow:'Разрешить',deny:'Запретить',later:'Не сейчас, спросить в другой раз',
  wants:{microphone:'к микрофону',camera:'к камере',geolocation:'к вашему местоположению',notifications:'к показу уведомлений',clipboard:'к чтению буфера обмена'},
  kinds:{microphone:'Микрофон',camera:'Камера',geolocation:'Местоположение',notifications:'Уведомления',clipboard:'Чтение буфера обмена'},
  none:'Пока ничего. Когда сайту понадобится камера, микрофон, местоположение или уведомления, Rux спросит вас, а ответ появится здесь.',
  hint:'Выключатель разрешает или запрещает доступ. Корзина забывает ответ, и сайт спросит снова. Открытую страницу после этого обновите.',forget:'Забыть ответ'},
 en:{asks:'wants access to',and:' and ',allow:'Allow',deny:'Block',later:'Not now, ask another time',
  wants:{microphone:'your microphone',camera:'your camera',geolocation:'your location',notifications:'notifications',clipboard:'read the clipboard'},
  kinds:{microphone:'Microphone',camera:'Camera',geolocation:'Location',notifications:'Notifications',clipboard:'Reading the clipboard'},
  none:'Nothing yet. When a site needs the camera, the microphone, your location or notifications, Rux asks you and keeps the answer here.',
  hint:'The switch allows or blocks access. The bin forgets the answer, and the site asks again. Reload the open page afterwards.',forget:'Forget the answer'}
};
const pictures = {microphone:'mic',camera:'camera',geolocation:'place',notifications:'bell',clipboard:'copy'};
// The line appears by itself. A click meant for something else must not answer it.
export const PAUSE = 600;

/** The name of a site. An unprotected address keeps its scheme so that it is noticed. */
export const siteName = origin => origin.startsWith('https://') ? host(origin) : origin;

let shown, ready;
export function renderQuestion({question,language,send,byId,label}) {
 const line = byId('question'), w = words[language];
 line.hidden = !question;
 if (!question) { shown = undefined; return; }
 const key = JSON.stringify([language,question]);
 if (shown === key) return;
 shown = key;
 setIcon(byId('questionIcon'),pictures[question.kinds[0]]);
 byId('questionSite').textContent = siteName(question.origin);
 byId('questionText').textContent = w.asks + ' ' + question.kinds.map(kind => w.wants[kind]).join(w.and);
 line.title = byId('questionSite').textContent + ' ' + byId('questionText').textContent;
 const buttons = [['permitAllow',w.allow,true],['permitDeny',w.deny,false],['permitLater',w.later,null]];
 for (const [id,text,allow] of buttons) {
  const button = byId(id);
  if (id === 'permitLater') label(button,text); else button.textContent = text;
  button.disabled = true;
  button.onclick = () => send('permit',{ids:question.ids,allow});
 }
 clearTimeout(ready);
 ready = setTimeout(() => { for (const [id] of buttons) byId(id).disabled = false; },PAUSE);
}

export function renderRights({rights,language,send,byId,label}) {
 if (!rights) return;
 const list = byId('rights'), w = words[language], key = JSON.stringify([language,rights]);
 if (!list || list.dataset.key === key) return;
 list.dataset.key = key;
 const node = (tag,text) => { const made = document.createElement(tag); made.textContent = text; return made; };
 if (!rights.length) { list.replaceChildren(node('p',w.none)); return; }
 list.replaceChildren(node('p',w.hint),...rights.map(({origin,kind,allow}) => {
  const row = document.createElement('div'), text = document.createElement('span'), box = document.createElement('input'), forget = document.createElement('button');
  row.className = 'right';
  text.className = 'words';
  text.append(node('strong',siteName(origin)),node('small',w.kinds[kind]));
  box.type = 'checkbox';
  box.checked = allow;
  label(box,siteName(origin) + ' · ' + w.kinds[kind]);
  box.onchange = () => send('setRight',{origin,kind,allow:box.checked});
  forget.className = 'icon';
  forget.append(icon('trash'));
  label(forget,w.forget);
  forget.onclick = () => send('setRight',{origin,kind,allow:null});
  row.append(siteIcon(origin),text,box,forget);
  return row;
 }));
}
