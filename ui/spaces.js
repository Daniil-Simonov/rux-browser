import { setIcon } from './icons.js';
const icons=['home','book','case','star','leaf'];
const colors=['green','blue','amber','rose','violet'];
const labels={
 ru:{title:'Рабочие пространства',info:'Вкладки разделены, профиль общий. При удалении пространства страницы перейдут в оставшееся пространство без групп. Переключение — Ctrl+Alt+← и Ctrl+Alt+→.',
     name:'Название',icon:'Значок',color:'Цвет',create:'Создать',edit:'Изменить',remove:'Удалить',move:'Перенести вкладку',colors:['Зелёный','Синий','Янтарный','Розовый','Фиолетовый'],icons:['Дом','Книга','Дело','Звезда','Лист']},
 en:{title:'Workspaces',info:'Separate tabs with a shared profile. Removing a workspace keeps its pages without groups. Switch using Ctrl+Alt+← and Ctrl+Alt+→.',
     name:'Name',icon:'Icon',color:'Color',create:'Create',edit:'Edit',remove:'Remove',move:'Move tab here',colors:['Green','Blue','Amber','Rose','Violet'],icons:['Home','Book','Case','Star','Leaf']}
};

let signature='',editing=null,dirty=false;
export function renderSpaces({spaces,tabs,open,l,language,send,byId,label}) {
  const words=labels[language], trigger=byId('spaces');
  const current=spaces.items.find(space=>space.id===spaces.current);
  setIcon(trigger,current.label.icon);
  for(const id of ['spaceClose','spaceReset']) setIcon(byId(id),'close');
  trigger.dataset.color=current.label.color;
  label(trigger,words.title+' · '+current.label.name+' (Ctrl+Shift+E)');
  trigger.onclick=()=>send(open?'dismiss':'spaces');
  byId('spacePanel').hidden=!open;
  if(!open) {signature='';editing=null;dirty=false;return;}
  const next=JSON.stringify([language,spaces,tabs.active]);
  if(signature===next) return;
  const initial=!signature;
  signature=next;
  const name=byId('spaceName'), icon=byId('spaceIcon'), color=byId('spaceColor');
  // Rebuilding the lists must not drop an edit in progress.
  const draft=dirty && {name:name.value,icon:icon.value,color:color.value,editing};
  name.oninput=icon.onchange=color.onchange=()=>{dirty=true;};
  const dispatch=action=>send('workspace',{action});
  byId('spaceTitle').textContent=words.title;
  byId('spaceInfo').textContent=words.info;
  name.placeholder=words.name;
  label(name,words.name);
  label(icon,words.icon);
  label(color,words.color);
  label(byId('spaceClose'),l.dismiss);
  byId('spaceClose').onclick=()=>send('dismiss');
  color.replaceChildren(...colors.map((c,i)=>new Option(words.colors[i],c)));
  icon.replaceChildren(...icons.map((id,i)=>new Option(words.icons[i],id)));
  function edit(space) {
    editing=space?.id??null;
    dirty=false;
    name.value=space?.label.name||'';
    icon.value=space?.label.icon??'case';
    color.value=space?.label.color??colors[spaces.items.length%colors.length];
    byId('spaceSubmit').textContent=space?l.save:words.create;
    byId('spaceSubmit').disabled=!space && spaces.items.length>=32;
    byId('spaceReset').hidden=!space;
  }
  edit(spaces.items.find(s=>s.id===editing));
  if(draft && draft.editing===editing) {
    for(const [field,key] of [[name,'name'],[icon,'icon'],[color,'color']]) field.value=draft[key];
    dirty=true;
  }
  label(byId('spaceReset'),l.cancel);
  byId('spaceReset').onclick=()=>edit(null);
  byId('spaceForm').onsubmit=e=>{
    e.preventDefault();
    const label={name:name.value.trim(),color:color.value,icon:icon.value};
    if(!label.name) {name.focus();return;}
    dispatch(editing?{kind:'rename',id:editing,label}:{kind:'create',label});
    edit(null);
  };
  byId('spaceList').replaceChildren(...spaces.items.map(space=>{
    const row=document.createElement('div'), id=space.id;
    row.className='groupRow';
    row.dataset.color=space.label.color;
    function button(text,click) {
      const element=document.createElement('button');
      element.textContent=text;
      element.onclick=click;
      row.append(element);
      return element;
    }
    const select=button(space.label.name+' · '+space.count,()=>dispatch({kind:'select',id}));
    select.className='groupLabel';
    select.setAttribute('aria-current',String(id===spaces.current));
    button(words.move,()=>dispatch({kind:'move',target:id,tab:tabs.active})).disabled=id===spaces.current;
    button(words.edit,()=>{edit(space);name.focus();name.select();});
    button(words.remove,()=>dispatch({kind:'remove',id})).disabled=spaces.items.length<2;
    return row;
  }));
  if(initial) name.focus();
}
