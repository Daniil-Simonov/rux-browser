import { setIcon } from './icons.js';
const strings={
 ru:{hint:'Откройте сайты в отдельных вкладках и выберите от двух до четырёх. Размеры задаются в долях. Для выбора области нажмите на её страницу или вкладку.',
   cols:'Рядом',rows:'Друг под другом',apply:'Применить',exit:'Завершить разделение',direction:'Расположение',size:'Размер'},
 en:{hint:'Open sites in separate tabs and choose two to four. Sizes are relative. Click a page or tab to focus it.',
   cols:'Side by side',rows:'Stacked',apply:'Apply',exit:'End split',direction:'Layout',size:'Size'}
};
// `draft` returns choices that were changed but not applied yet.
let previous='',applied='',draft=null;
export function renderSplit({open,tabs,l,language,send,byId,label}) {
  const trigger=byId('split'), words=strings[language];
  setIcon(trigger,'split');
  setIcon(byId('splitClose'),'close');
  label(trigger,'Rux Split (Ctrl+Shift+S)');
  trigger.setAttribute('aria-pressed',String(!!tabs.split));
  trigger.onclick=()=>send(open?'dismiss':'splitPanel');
  byId('splitPanel').hidden=!open;
  if(!open) {previous='';draft=null;return;}
  const pages=tabs.items.filter(t=>t.url);
  const signature=JSON.stringify([language,tabs.split,tabs.active,pages.map(t=>[t.id,t.url])]);
  if(signature===previous) return;
  previous=signature;
  const current=JSON.stringify(tabs.split??null);
  const kept=draft && applied===current ? draft() : null;
  draft=null;
  applied=current;
  const apply=byId('applySplit'), exit=byId('endSplit'), layout=byId('orientation');
  byId('splitHint').textContent=words.hint;
  label(byId('splitClose'),l.dismiss);
  byId('splitClose').onclick=()=>send('dismiss');
  label(layout,words.direction);
  layout.replaceChildren(new Option(words.cols,'cols'),new Option(words.rows,'rows'));
  layout.value=kept?.layout ?? (tabs.split?.rows?'rows':'cols');
  layout.onchange=touch;
  exit.hidden=!tabs.split;
  exit.textContent=words.exit;
  exit.onclick=()=>send('setSplit',{split:null});
  apply.textContent=words.apply;
  const ids=tabs.split?.ids || pages.slice().sort((a,b)=>Number(b.id===tabs.active)-Number(a.id===tabs.active)).slice(0,2).map(t=>t.id);
  const rows=pages.map(tab=>{
    const row=document.createElement('label'), check=document.createElement('input');
    const title=document.createElement('span'), weight=document.createElement('select');
    title.textContent=tab.title||tab.url;
    title.title=tab.url;
    check.type='checkbox';
    const choice=kept?.pages.get(tab.id);
    check.checked=kept?!!choice?.checked:ids.includes(tab.id);
    check.onchange=()=>{touch();update();};
    weight.onchange=touch;
    label(weight,words.size+' · '+tab.url);
    for(let i=1;i<=4;i++) weight.append(new Option(i+'×',String(i)));
    weight.value=choice?.weight ?? String(tabs.split?.weights[ids.indexOf(tab.id)]||1);
    row.append(check,title,weight);
    return {row,check,weight,id:tab.id};
  });
  function touch(){
    draft=()=>({layout:layout.value,pages:new Map(rows.map(r=>[r.id,{checked:r.check.checked,weight:r.weight.value}]))});
  }
  if(kept) touch();
  function update(){
    const count=rows.filter(r=>r.check.checked).length;
    apply.disabled=count<2||count>4;
    for(const {check,weight} of rows){
      check.disabled=!check.checked&&count>=4;
      weight.disabled=!check.checked;
    }
  }
  byId('paneList').replaceChildren(...rows.map(r=>r.row));
  update();
  apply.onclick=()=>{
    const chosen=rows.filter(r=>r.check.checked);
    send('setSplit',{split:{ids:chosen.map(r=>r.id),rows:layout.value==='rows',weights:chosen.map(r=>Number(r.weight.value))}});
  };
}
