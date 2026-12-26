import { icon } from './icons.js';
const names=['quick','session','clock','favorites','recent','note'];
const labels={
 ru:{setup:'Блоки на странице',quick:'Быстрый доступ',session:'Обзор вкладок',clock:'Часы и дата',favorites:'Избранные закладки',recent:'Недавние страницы',note:'Моя заметка',up:'Выше',down:'Ниже',saved:'Сохранено',unsaved:'Изменения не сохранены'},
 en:{setup:'Blocks on the page',quick:'Quick access',session:'Tab overview',clock:'Clock and date',favorites:'Favorite bookmarks',recent:'Recent pages',note:'My note',up:'Move up',down:'Move down',saved:'Saved',unsaved:'Unsaved changes'}
};

export function changeWidgets(current,name,step) {
  const result=current.slice();
  if(!names.includes(name)) return result;
  const i=result.indexOf(name);
  if(!step) {
    if(i===-1) result.push(name);
    else result.splice(i,1);
  } else if(i>=0 && i+step>=0 && i+step<result.length) {
    result.splice(i,1);
    result.splice(i+step,0,name);
  }
  return result;
}

let active=false, language, timer, pendingNote=false;
export function renderWidgets({visible,language:lang,l,byId,send}) {
  if(!visible) {
    active=false;
    clearTimeout(timer);
    return;
  }
  if(active && lang===language) return;
  active=true;
  language=lang;
  const words=labels[lang], input=byId('dashNote');
  const save=config=>send('dashboard',{save:config});
  const section=name=>byId(name==='session'?'dashboard':'widget-'+name);
  byId('widgetHeading').textContent=words.setup;
  byId('saveNote').textContent=l.save;
  input.setAttribute('aria-label',words.note);
  input.oninput=()=>{
    pendingNote=true;
    byId('noteStatus').textContent=words.unsaved;
  };

  const seconds=()=>document.documentElement.hasAttribute('data-seconds');
  function updateClock() {
    const date=new Date();
    byId('clockTime').textContent=date.toLocaleTimeString(lang,{hour:'2-digit',minute:'2-digit',second:seconds()?'2-digit':undefined});
    byId('clockDate').textContent=date.toLocaleDateString(lang,{weekday:'long',month:'long',day:'numeric'});
    clearTimeout(timer);
    timer=setTimeout(updateClock,seconds() ? 1000-date.getMilliseconds() : 10000);
  }
  window.updateClock=()=>{ if(active && !section('clock').hidden) updateClock(); };
  window.updateDashboard=data=>{
    if(!active) return;
    const {config}=data, current=config.widgets;
    if(!pendingNote) input.value=config.note;
    if(pendingNote && input.value===config.note) {
      pendingNote=false;
      byId('noteStatus').textContent=words.saved;
    }
    byId('saveNote').onclick=()=>save({...config,note:input.value});
    clearTimeout(timer);
    if(current.includes('clock')) updateClock();

    for(const name of names) section(name).hidden=!current.includes(name);
    for(const name of current) {
      const node=section(name);
      // The clock has its own place in the corner.
      if(name!=='clock') byId('widgetGrid').append(node);
      if(name==='note'||name==='favorites'||name==='recent') node.querySelector('h2').textContent=words[name];
      if(name!=='favorites' && name!=='recent') continue;
      const rows=node.querySelector('.dashEntries');
      rows.replaceChildren(...data[name].map(entry=>{
        const item=document.createElement('button');
        item.textContent=entry.title||entry.url;
        item.title=entry.url;
        item.onclick=()=>send('navigate',{value:entry.url});
        return item;
      }));
      if(!data[name].length) rows.textContent=name==='favorites' ? (lang==='ru'?'Отметьте закладки звездой в библиотеке.':'Star bookmarks in the library.') : l.empty;
    }
    const all=current.concat(names.filter(n=>!current.includes(n)));
    byId('widgetControls').replaceChildren(...all.map(name=>{
      const row=document.createElement('div'), label=document.createElement('label');
      const toggle=document.createElement('input'), index=current.indexOf(name);
      toggle.type='checkbox';
      toggle.checked=index>=0;
      const change=step=>save({...config,widgets:changeWidgets(current,name,step)});
      toggle.onchange=()=>change(0);
      label.append(toggle,words[name]);
      row.append(label);
      for(const step of name==='clock' ? [] : [-1,1]) {
        const move=document.createElement('button');
        move.type='button';
        move.className='icon';
        move.append(icon(step===-1?'up':'down'));
        move.setAttribute('aria-label',(step===-1?words.up:words.down)+' · '+words[name]);
        move.disabled=index<0 || index+step<0 || index+step>=current.length;
        move.onclick=()=>change(step);
        row.append(move);
      }
      return row;
    }));
  };
  send('dashboard',{save:null});
}
