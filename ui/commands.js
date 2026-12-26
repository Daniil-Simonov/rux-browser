import { setIcon } from './icons.js';
const labels = {
  ru:{translate:'Перевести страницу',reopen:'Вернуть закрытую вкладку',pip:'Видео поверх окон',full:'Во весь экран',zoomIn:'Увеличить страницу',zoomOut:'Уменьшить страницу',zoomReset:'Масштаб 100%',go:'Открыть', next:'Следующая вкладка', prev:'Предыдущая вкладка',groups:'Группы вкладок',query:'Найти действие или вкладку',empty:'Совпадений нет',
      tab:'Вкладка',help:'↑ ↓  Выбор    Enter  Открыть    Esc  Закрыть'},
  en:{translate:'Translate page',reopen:'Reopen closed tab',pip:'Video above windows',full:'Full screen',zoomIn:'Zoom in',zoomOut:'Zoom out',zoomReset:'Zoom 100%',go:'Open',next:'Next tab',prev:'Previous tab',groups:'Tab groups',query:'Find an action or tab',empty:'No matches',
      tab:'Tab',help:'↑ ↓  Select    Enter  Open    Esc  Close'}
};

// The query only filters known actions. Page titles never become commands.
export function commandList(tabs,l,language) {
  const words = labels[language];
  const actions = [
    {title:l.new,op:'new',hint:'Ctrl+T'},
    {title:words.groups,op:'groups',hint:'Ctrl+Shift+G'},
    {title:language==='ru'?'Рабочие пространства':'Workspaces',op:'spaces',hint:'Ctrl+Shift+E'},
    {title:'Rux Split',op:'splitPanel',hint:'Ctrl+Shift+S'},
    {title:l.bookmarks,op:'library',args:{list:'bookmarks',page:0}},
    {title:l.history,op:'library',args:{list:'history',page:0},hint:'Ctrl+H'},
    {title:l.downloads,op:'downloads',hint:'Ctrl+J'},
    {title:l.settings,op:'settings',hint:'Rux Themes'},
    {title:language==='ru'?'Расширения':'Extensions',op:'extensions'},
    {title:words.translate,op:'translate'},
    {title:l.language,op:'language'},
    {title:words.reopen,op:'reopen',hint:'Ctrl+Shift+T'},
    {title:words.pip,op:'pip',hint:'Ctrl+Shift+X'},
    {title:words.full,op:'fullscreen',hint:'F11'},
    {title:words.zoomIn,op:'zoom',args:{step:1},hint:'Ctrl++'},
    {title:words.zoomOut,op:'zoom',args:{step:-1},hint:'Ctrl+−'},
    {title:words.zoomReset,op:'zoom',args:{step:0},hint:'Ctrl+0'},
    {title:words.next,op:'next',hint:'Ctrl+Tab'},
    {title:words.prev,op:'previous',hint:'Ctrl+Shift+Tab'},
    {title:tabs.items.find(t=>t.id===tabs.active)?.pinned?l.unpin:l.pin,op:'togglePin',hint:'Ctrl+Shift+P'},
    ...['system','light','dark','sand','ocean'].map(theme=>({
      title:l[theme]||theme,op:'setTheme',args:{theme},hint:l.theme
    }))
  ];
  const groups = new Map(tabs.groups.map(g=>[g.id,g.name]));
  for (const tab of tabs.items) {
    if (tab.id===tabs.active) continue;
    const hint = [words.tab,groups.get(tab.group),tab.pinned?l.pinned:''].filter(Boolean).join(' · ');
    actions.push({title:tab.title||tab.url||l.new, hint, url:tab.url, op:'select', args:{id:tab.id}});
  }
  return actions;
}

export function matches(actions,query) {
  const terms = query.toLowerCase().trim().split(/\s+/);
  const exact=[], fuzzy=[];
  for(const item of actions) {
    const text = [item.title,item.hint,item.url].join(' ').toLowerCase();
    if(terms.every(term=>text.includes(term))) exact.push(item);
    else if(terms.every(term=>{
      let from=0;
      for(const char of term) {
        const pos=text.indexOf(char,from);
        if(pos<0) return false;
        from=pos+char.length;
      }
      return true;
    })) fuzzy.push(item);
  }
  return exact.concat(fuzzy);
}

// Keep a selection across page title changes. Never substitute another tab
// if the previous match disappeared while the user was about to press Enter.
export function selectionIndex(rows, current) {
  if (!current) return rows.length ? 0 : -1;
  return rows.findIndex(row => row.op===current.op &&
    row.args?.id===current.args?.id && row.args?.list===current.args?.list &&
    row.args?.theme===current.args?.theme && row.args?.value===current.args?.value && row.args?.step===current.args?.step && row.source===current.source);
}

export function addressAction(query, language) {
  const raw=query.trim();
  if (!raw || /[\s\\]/.test(raw)) return null;
  try {
    const explicit=/^https?:\/\//i.test(raw);
    const url=new URL(explicit?raw:'https://'+raw);
    if(url.username||url.password||(!explicit && !url.hostname.includes('.') &&
        url.hostname!=='localhost' && !url.hostname.startsWith('['))) return null;
    return {title:url.href,hint:labels[language].go,op:'navigate',args:{value:url.href}};
  } catch {return null;}
}

let timer, libraryRows=[];
let signature = '', chosen = -1, selected = null;
export function renderCommands({open,tabs,l,language,send,byId,label}) {
  const panel = byId('commandPanel'), input = byId('commandQuery');
  const results = byId('commandResults'), trigger = byId('commands');
  const words = labels[language], initial = panel.hidden;
  trigger.onclick = () => send('palette');
  label(trigger,'Rux Command (Ctrl+K)');
  trigger.setAttribute('aria-expanded',String(open));
  setIcon(byId('commandClose'),'close');
  panel.hidden = !open;
  if (!open) {
    if (!initial) {
      clearTimeout(timer);
      libraryRows=[];
      window.libraryMatches=null;
      input.value = '';
      input.oninput = input.onkeydown = null;
      results.replaceChildren();
      signature = '';
      chosen = -1;
      selected = null;
    }
    return;
  }
  const actions = commandList(tabs,l,language);
  const next = JSON.stringify([language,actions]);
  if (next === signature) return;
  signature = next;
  label(byId('commandClose'),l.dismiss);
  byId('commandClose').onclick = () => send('dismiss');
  label(input,words.query);
  input.placeholder = words.query;
  let filtered = [];

  function select(index) {
    const count = filtered.length;
    if (!count || index == null) {
      chosen = -1;
      // Retain identity across further updates until a new explicit choice.
      input.removeAttribute('aria-activedescendant');
      return;
    }
    results.children[chosen]?.setAttribute('aria-selected','false');
    chosen = (index+count)%count;
    selected = filtered[chosen];
    const node = results.children[chosen];
    node.setAttribute('aria-selected','true');
    input.setAttribute('aria-activedescendant',node.id);
    node.scrollIntoView({block:'nearest'});
  }
  function run(item) {
    if (!item) return;
    if (item.op==='setTheme') send('dismiss');
    send(item.op,item.args);
  }
  function draw(keep) {
    filtered = matches(actions,input.value);
    const address=addressAction(input.value,language);
    if(address) filtered.unshift(address);
    for(const entry of libraryRows) {
      filtered.push({title:entry.title||entry.url,hint:l[entry.list]+' · '+entry.url,
        url:entry.url,op:'navigate',args:{value:entry.url},source:entry.list});
    }
    byId('commandHint').textContent = filtered.length ? words.help : words.empty;
    results.replaceChildren(...filtered.map((item,index) => {
      const row = document.createElement('div'), title = document.createElement('span');
      const detail = document.createElement('small');
      row.id = 'action-'+index;
      row.setAttribute('role','option');
      title.textContent = item.title;
      detail.textContent = item.hint||'';
      row.title = item.url||item.title;
      row.append(title,detail);
      row.onmousedown = e => e.preventDefault();
      row.onclick = () => run(item);
      return row;
    }));
    const index = selectionIndex(filtered,keep);
    select(index===-1 ? null : index);
  }
  window.libraryMatches = ({query,rows}) => {
    if (panel.hidden || input.value!==query) return;
    libraryRows=rows||[];
    draw(selected);
    if(!rows) byId('commandHint').textContent=l.operation;
  };
  input.oninput = () => {
    clearTimeout(timer);
    libraryRows=[];
    selected=null;
    draw(null);
    const query=input.value;
    if(query.trim()) timer=setTimeout(()=>send('find',{query}),150);
  };
  input.onkeydown = e => {
    if (e.isComposing) return;
    switch(e.key) {
      case 'ArrowDown': select(chosen+1); break;
      case 'ArrowUp': select(chosen<0 ? -1 : chosen-1); break;
      case 'Enter': run(filtered[chosen]); break;
      case 'Escape': send('dismiss'); break;
      default: return;
    }
    e.preventDefault();
  };
  draw(selected);
  if (initial) input.focus();
}
