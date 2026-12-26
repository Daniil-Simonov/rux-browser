import { icon, iconVersion, setIcon, siteIcon } from './icons.js';
const colors = ['green','blue','amber','rose','violet'];
const labels = {
 ru: {
   heading:'Группы вкладок', name:'Название группы', color:'Цвет группы',
   colors:['Зелёный','Синий','Янтарный','Розовый','Фиолетовый'],
   create:'Создать', edit:'Изменить', remove:'Разгруппировать', move:'Переместить вкладки',
   mute:'Выключить звук вкладки', unmute:'Включить звук вкладки',
   none:'Без группы', expand:'Развернуть', collapse:'Свернуть', limit:'Достигнут предел в 64 группы.',
   hint:'Новая группа получит активную вкладку. При разгруппировке все страницы останутся открыты.',
   locked:'Закреплённые вкладки остаются отдельно. Новая группа будет пустой.'
 },
 en: {
   heading:'Tab groups', name:'Group name', color:'Group color',
   colors:['Green','Blue','Amber','Rose','Violet'],
   create:'Create', edit:'Edit', remove:'Ungroup', move:'Move tabs',
   mute:'Mute tab', unmute:'Unmute tab',
   none:'No group', expand:'Expand', collapse:'Collapse', limit:'Limit of 64 groups reached.',
   hint:'New groups include the active tab. Ungrouping keeps all pages open.',
   locked:'Pinned tabs stay separate. The new group will be empty.'
 }
};

function button(text, action) {
 const node = document.createElement('button');
 node.type = 'button';
 node.textContent = text;
 node.onclick = action;
 return node;
}

let lastStrip = '', lastPanel = '', editing = null, dirty = false;

function drawPanel({tabs, l, byId, label, send, language}, words, dispatch) {
 const field = byId('groupName'), color = byId('groupColor');
 const active = tabs.items.find(t => t.id === tabs.active);
 const full = tabs.groups.length >= 64;
 const update = group => {
   editing = group?.id ?? null;
   dirty = false;
   field.value = group?.name ?? '';
   color.value = group?.color ?? colors[tabs.groups.length % colors.length];
   byId('groupReset').hidden = !group;
   byId('groupSubmit').textContent = group ? l.save : words.create;
   byId('groupSubmit').disabled = full && !group;
 };
 const signature = JSON.stringify([language,tabs.groups,tabs.active,tabs.items.map(t=>[t.id,t.pinned,t.group])]);
 if (lastPanel !== signature) {
   // Rebuilding the lists must not drop an edit in progress.
   const draft = dirty && {name:field.value,color:color.value,editing};
   field.oninput = color.onchange = () => { dirty = true; };
   byId('groupHeading').textContent = words.heading;
   byId('moveHeading').textContent = words.move;
   byId('groupInfo').textContent = full ? words.limit : active.pinned ? words.locked : words.hint;
   label(byId('groupClose'), l.dismiss);
   byId('groupClose').onclick = () => send('dismiss');
   label(byId('groupReset'), l.cancel);
   byId('groupReset').onclick = () => update(null);
   label(field, words.name);
   field.placeholder = words.name;
   label(color, words.color);
   color.replaceChildren(...colors.map((c,i) => new Option(words.colors[i],c)));
   update(tabs.groups.find(g=>g.id===editing));
   if (draft && draft.editing === editing) {
     field.value = draft.name;
     color.value = draft.color;
     dirty = true;
   }
   byId('groupForm').onsubmit = e => {
     e.preventDefault();
     const name = field.value.trim();
     if (!name) { field.focus(); return; }
     const change = {name,color:color.value};
     dispatch(editing ? {kind:'edit',id:editing,...change} : {kind:'create',...change});
     update(null);
   };
   const rows = tabs.groups.map(group => {
     const row = document.createElement('div'), id = group.id;
     row.className = 'groupRow';
     row.dataset.color = group.color;
     const count = tabs.items.filter(t => t.group === id).length;
     const toggle = button((group.collapsed?'▸ ':'▾ ')+group.name+' · '+count, () => dispatch({kind:'toggle',id}));
     toggle.className = 'groupLabel';
     toggle.setAttribute('aria-expanded',String(!group.collapsed));
     label(toggle,(group.collapsed?words.expand:words.collapse)+' · '+group.name);
     const edit = button(words.edit, () => {update(group);field.focus();field.select();});
     const remove = button(words.remove, () => dispatch({kind:'remove',id}));
     row.append(toggle,edit,remove);
     return row;
   });
   byId('groupList').replaceChildren(...rows);
   byId('moveList').replaceChildren(...tabs.items.map(tab => {
     const row = document.createElement('label');
     row.className = 'groupRow';
     row.append(document.createElement('span'));
     if (tab.pinned) {
       const pin = document.createElement('small');
       pin.textContent = l.pinned;
       row.append(pin);
     } else {
       const select = document.createElement('select');
       select.append(new Option(words.none,''), ...tabs.groups.map(g=>new Option(g.name,String(g.id))));
       select.value = String(tab.group ?? '');
       select.onchange = () => dispatch({kind:'move',tab:tab.id,target:Number(select.value)||null});
       row.append(select);
     }
     return row;
   }));
   if (!lastPanel) field.focus();
   lastPanel = signature;
 }
 // Title changes during a page load should not reset an edit in progress.
 tabs.items.forEach((tab,i) => {
   const node = byId('moveList').children[i].firstChild;
   node.textContent = (tab.id===tabs.active?'●  ':'')+(tab.title||tab.url||l.new);
   node.title = tab.url;
 });
}

function tabPicture(tab) {
 if (tab.loading && !tab.error && !tab.sleeping) {
   const wheel = document.createElement('span');
   wheel.className = 'spin';
   return wheel;
 }
 if (tab.url) return siteIcon(tab.url);
 const home = document.createElement('span');
 home.append(icon('home'));
 return home;
}

export function renderTabs(context) {
 const {tabs, groupsOpen, language, l, byId, send, label} = context;
 const words = labels[language];
 const dispatch = action => send('group',{action});
 const open = byId('groups');
 setIcon(open,'groups');
 setIcon(byId('groupClose'),'close');
 setIcon(byId('groupReset'),'close');
 label(open,words.heading+' (Ctrl+Shift+G)');
 open.setAttribute('aria-expanded',String(groupsOpen));
 open.onclick = () => send(groupsOpen?'dismiss':'groups');
 byId('groupPanel').hidden = !groupsOpen;
 if (groupsOpen) drawPanel(context, words, dispatch);
 else { lastPanel = ''; editing = null; dirty = false; }
 const key = JSON.stringify([language,tabs.groups,tabs.active,tabs.items.map(t=>[t.id,t.title,t.url,t.pinned,t.group,t.audio,t.muted,t.sleeping,t.loading,t.error]),iconVersion()]);
 if (key === lastStrip) return;
 lastStrip = key;
 const strip = byId('tabs');
 const fragment = document.createDocumentFragment();
 const groups = new Map(tabs.groups.map(g => [g.id,g]));
 let previous = null;
 for (const t of tabs.items) {
   const group = groups.get(t.group);
   if (group && previous !== t.group) {
     const chip = button((group.collapsed?'▸ ':'▾ ')+group.name, () => dispatch({kind:'toggle',id:t.group}));
     chip.className = 'groupLabel chip';
     chip.dataset.color = group.color;
     chip.setAttribute('aria-expanded',String(!group.collapsed));
     label(chip,(group.collapsed?words.expand:words.collapse)+' · '+group.name);
     fragment.append(chip);
   }
   previous = t.group;
   if (group?.collapsed && tabs.active !== t.id) continue;
   const box = document.createElement('div');
   box.className = t.id === tabs.active ? 'tab active' : 'tab';
   box.classList.toggle('pinned',t.pinned);
   if (group) box.dataset.color = group.color;
   const title = t.title || t.url || l.new, name = document.createElement('span');
   name.className = 'name';
   name.textContent = title;
   const select = button('', () => send('select',{id:t.id}));
   select.append(tabPicture(t),name);
   select.setAttribute('role','tab');
   select.setAttribute('aria-selected', String(t.id === tabs.active));
   label(select,(t.pinned?l.pinned+' · ':group?group.name+' · ':'')+title);
   const close = button('', () => send('close',{id:t.id}));
   close.className = 'shut';
   close.append(icon('close'));
   label(close,l.close);
   box.classList.toggle('sleeping',t.sleeping);
   // The wheel button closes a tab, as in other browsers.
   box.onauxclick = e => { if (e.button === 1) { e.preventDefault(); send('close',{id:t.id}); } };
   box.append(select);
   if (t.audio || t.muted) {
     const sound = button('', () => send('mute',{id:t.id}));
     sound.append(icon(t.muted?'muted':'sound'));
     sound.className = 'sound';
     label(sound,t.muted?words.unmute:words.mute);
     box.append(sound);
   }
   box.append(close);
   fragment.append(box);
 }
 strip.replaceChildren(fragment);
 strip.querySelector('.active')?.scrollIntoView({block:'nearest',inline:'nearest'});
}
