const labels = {
  ru: {tabs:'Вкладки', groups:'Группы', current:'Текущая'},
  en: {tabs:'Tabs', groups:'Groups', current:'Current'}
};

export function tabRows(tabs, l) {
  const groups = new Map(tabs.groups.map(g => [g.id,g.name]));
  return tabs.items.map(tab => ({
    id:tab.id, active:tab.id===tabs.active,
    title:tab.title || tab.url || l.new,
    note:tab.pinned ? l.pinned : groups.get(tab.group) || ''
  }));
}

let previous = '', lastTab;
export function renderDashboard({tabs, visible, language, l, byId, send}) {
  const list = byId('dashList'), toggle = byId('dashTabs');
  const words = labels[language];
  function expand(value) {
    list.hidden = !value;
    toggle.setAttribute('aria-expanded',String(value));
    if (!value) {
      list.replaceChildren();
      previous = '';
    }
  }
  if (!visible || tabs.active !== lastTab) expand(false);
  lastTab = tabs.active;
  if (!visible) return;

  toggle.textContent = words.tabs+' · '+tabs.items.length;
  byId('dashGroups').textContent = words.groups+' · '+tabs.groups.length;
  byId('dashGroups').onclick = () => send('groups');
  for (const name of ['Bookmarks','History']) {
    const button = byId('dash'+name), list = name.toLowerCase();
    button.textContent = l[list];
    button.onclick = () => send('library',{list,page:0});
  }

  function draw() {
    if (list.hidden) return;
    const rows = tabRows(tabs,l);
    const signature = JSON.stringify([language,rows]);
    if (signature === previous) return;
    previous = signature;
    list.replaceChildren(...rows.map(row => {
      const button = document.createElement('button');
      const title = document.createElement('span'), tag = document.createElement('small');
      title.textContent = row.title;
      tag.textContent = [row.note,row.active ? words.current : ''].filter(Boolean).join(' · ');
      button.disabled = row.active;
      button.onclick = () => send('select',{id:row.id});
      button.append(title,tag);
      return button;
    }));
  }
  toggle.onclick = () => { expand(list.hidden); draw(); };
  draw();
}
