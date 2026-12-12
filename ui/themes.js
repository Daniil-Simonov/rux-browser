const names=['accent','background','panel'];
const labels={
 ru:{customLabel:'Свои цвета',accentLabel:'Акцент',backgroundLabel:'Фон',panelLabel:'Панели',preview:'Предпросмотр',apply:'Применить',cancelTheme:'Отменить',resetTheme:'Системные цвета',importTheme:'Импорт из JSON',exportTheme:'Экспорт в JSON',invalid:'Нужны три цвета #RRGGBB в JSON.',hint:'Предпросмотр. Нажмите «Применить» для сохранения.',copy:'JSON выделен. Скопируйте его с помощью Ctrl+C.'},
 en:{customLabel:'Custom colors',accentLabel:'Accent',backgroundLabel:'Background',panelLabel:'Panels',preview:'Preview',apply:'Apply',cancelTheme:'Cancel',resetTheme:'System colors',importTheme:'Import JSON',exportTheme:'Export JSON',invalid:'Expected three #RRGGBB colors in JSON.',hint:'Preview. Choose Apply to save.',copy:'JSON selected. Press Ctrl+C to copy.'}
};
export function parseTheme(text) {
  if(typeof text!=='string'||text.length>1024) return null;
  try {
    const obj=JSON.parse(text);
    return obj && Object.keys(obj).length===3 &&
      names.every(k=>typeof obj[k]==='string' && /^#[0-9a-f]{6}$/i.test(obj[k])) ? obj : null;
  } catch {return null;}
}

function ink(hex) {
  const values=hex.slice(1).match(/../g).map(v=>parseInt(v,16)/255)
    .map(v=>v<=0.04045?v/12.92:((v+0.055)/1.055)**2.4);
  return values[0]*0.2126+values[1]*0.7152+values[2]*0.0722>0.179?'#000000':'#ffffff';
}

function paint(colors) {
  const root=document.documentElement;
  const vars=colors ? {
    bg:colors.background,surface:colors.panel,strip:colors.panel,accent:colors.accent,
    ink:ink(colors.background),muted:ink(colors.background),focus:ink(colors.background),
    'on-panel':ink(colors.panel),'on-accent':ink(colors.accent),
    line:'color-mix(in srgb,var(--ink) 24%,var(--bg))',
    hover:'color-mix(in srgb,var(--on-panel) 14%,var(--surface))',
    warn:ink(colors.background)
  } : {};
  for(const name of ['bg','surface','strip','accent','ink','muted','focus','on-panel','on-accent','line','hover','warn']) {
    if(colors) root.style.setProperty('--'+name,vars[name]);
    else root.style.removeProperty('--'+name);
  }
  root.toggleAttribute('data-custom',!!colors);
}

let previous, draft, wasOpen=false;
export function renderTheme({prefs,settings,byId,send}) {
  const l=labels[prefs.language], signature=JSON.stringify([prefs.colors,prefs.theme]);
  const status=byId('themeStatus'), json=byId('themeJson');
  const read=()=>Object.fromEntries(names.map(k=>[k,byId(k).value]));
  function write(colors) { for(const name of names) byId(name).value=colors[name]; }
  function reset() {
    draft=null;
    paint(prefs.colors);
    status.textContent='';
    if(!settings) return;
    const style=getComputedStyle(document.documentElement);
    write(prefs.colors||{
      accent:style.getPropertyValue('--accent').trim(),
      background:style.getPropertyValue('--bg').trim(),
      panel:style.getPropertyValue('--surface').trim().replace(/^#fff$/,'#ffffff')
    });
  }
  if(previous!==signature || wasOpen!==settings) reset();
  previous=signature;
  wasOpen=settings;
  if(settings) {
    for(const key of ['customLabel','accentLabel','backgroundLabel','panelLabel','preview','apply','cancelTheme','resetTheme','importTheme','exportTheme']) byId(key).textContent=l[key];
    const preview=()=>{draft=read();paint(draft);status.textContent=l.hint;};
    byId('preview').onclick=preview;
    byId('apply').onclick=()=>{send('colors',{colors:read()});status.textContent='';};
    byId('cancelTheme').onclick=reset;
    byId('resetTheme').onclick=()=>{reset();send('setTheme',{theme:'system'});};
    byId('exportTheme').onclick=()=>{
      json.value=JSON.stringify(read(),null,2);
      json.focus();json.select();status.textContent=l.copy;
    };
    byId('importTheme').onclick=()=>{
      const colors=parseTheme(json.value);
      if(!colors){status.textContent=l.invalid;return;}
      write(colors);preview();
    };
  }
  return (draft||prefs.colors) ? l.customLabel : null;
}
