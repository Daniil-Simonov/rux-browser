import { backdropOf, scenes } from './scenes.js';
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

function shine(hex) {
  const values=hex.slice(1).match(/../g).map(v=>parseInt(v,16)/255)
    .map(v=>v<=0.04045?v/12.92:((v+0.055)/1.055)**2.4);
  return values[0]*0.2126+values[1]*0.7152+values[2]*0.0722;
}
const ink=hex=>shine(hex)>0.179?'#14171b':'#f5f7fa';
/** Contrast of two colors, from 1 to 21. */
export function contrast(a,b) {
  const [low,high]=[shine(a),shine(b)].sort((x,y)=>x-y);
  return (high+0.05)/(low+0.05);
}

const hex=(h,s,l)=>{
  const part=n=>{const k=(n+h*12)%12;return Math.round(255*(l-s*Math.min(l,1-l)*Math.max(-1,Math.min(k-3,9-k,1)))).toString(16).padStart(2,'0');};
  return '#'+part(0)+part(8)+part(4);
};
function hsl(color) {
  const [r,g,b]=color.slice(1).match(/../g).map(v=>parseInt(v,16)/255);
  const high=Math.max(r,g,b), low=Math.min(r,g,b), d=high-low, l=(high+low)/2;
  if(!d) return [0,0,l];
  const h=high===r ? (g-b)/d+6 : high===g ? (b-r)/d+2 : (r-g)/d+4;
  return [h/6%1,d/(1-Math.abs(2*l-1)),l];
}
/** A whole set from one color. The accent moves in brightness until it can be seen. */
export function scheme(color,dark) {
  let [h,s,l]=hsl(color);
  const background=hex(h,Math.min(s,dark?0.4:0.6),dark?0.09:0.97), panel=hex(h,Math.min(s,dark?0.36:0.5),dark?0.15:0.92);
  for(let i=0;i<50 && contrast(hex(h,s,l),panel)<(dark?4.5:3);i++) l=Math.min(1,Math.max(0,l+(dark?0.02:-0.02)));
  return {accent:hex(h,s,l),background,panel};
}
/** Colors for a picture given as RGBA pixels: its strongest hue, dark or light like the picture. */
export function paletteOf(pixels) {
  const hues=Array.from({length:18},()=>[0,0,0,0]), code=(...v)=>'#'+v.map(x=>Math.round(x).toString(16).padStart(2,'0')).join('');
  let light=0, count=0;
  for(let i=0;i<pixels.length;i+=4) {
    if(pixels[i+3]<128) continue;
    const [r,g,b]=pixels.subarray(i,i+3), color=code(r,g,b), [h,s,l]=hsl(color);
    light+=shine(color);count++;
    const weight=s*(1-Math.abs(2*l-1)), hue=hues[Math.floor(h*18)%18];
    hue[0]+=weight;hue[1]+=r*weight;hue[2]+=g*weight;hue[3]+=b*weight;
  }
  const [weight,...sum]=hues.reduce((a,b)=>b[0]>a[0]?b:a);
  // Almost no color: a calm gray set.
  const color=weight>count*0.01 ? code(...sum.map(v=>v/weight)) : '#9aa3ad';
  return scheme(color,!(count && light/count>0.45));
}
export const isDark=color=>shine(color)<=0.179;

/** The colors in use: chosen by hand, or taken from the wallpaper. */
export function colorsOf(prefs,options) {
  if(prefs.colors) return prefs.colors;
  if(!options.tint || prefs.theme!=='system') return null;
  const name=backdropOf(options), scene=scenes[name];
  if(name==='own') return options.palette||null;
  return scene ? Object.fromEntries(names.map((name,i)=>[name,scene.colors[i]])) : null;
}

const painted=['bg','surface','strip','card','field','accent','ink','muted','focus','on-panel','on-accent','line','hover','warn','shadow'];
export function paint(colors) {
  const root=document.documentElement, dark=colors && shine(colors.panel)<=0.179;
  const {accent,background:bg,panel}=colors||{};
  const vars=colors ? {
    bg,surface:panel,accent,ink:ink(bg),'on-panel':ink(panel),'on-accent':ink(accent),
    strip:`color-mix(in srgb,${panel} ${dark?62:90}%,#000)`,
    field:`color-mix(in srgb,${bg} 72%,${dark?'#000':'#fff'})`,
    card:`color-mix(in srgb,${panel} 55%,${bg})`,
    muted:`color-mix(in srgb,${ink(bg)} 70%,${bg})`,
    // A pale accent must not make the selection and the focus invisible.
    focus:contrast(accent,bg)>=3 && contrast(accent,panel)>=3 ? accent : ink(bg),
    line:`color-mix(in srgb,${ink(panel)} 14%,${panel})`,
    hover:`color-mix(in srgb,${ink(panel)} 12%,${panel})`,
    warn:shine(bg)>0.179?'#9b3010':'#ffc09f',
    shadow:dark?'0 12px 40px #0008':'0 10px 34px #0000002b'
  } : {};
  for(const name of painted) {
    if(colors) root.style.setProperty('--'+name,vars[name]);
    else root.style.removeProperty('--'+name);
  }
  root.style.colorScheme=colors ? (dark?'dark':'light') : '';
  root.toggleAttribute('data-custom',!!colors);
}

let previous, draft, wasOpen=false;
export function renderTheme({prefs,options,settings,byId,send}) {
  const colors=colorsOf(prefs,options);
  const l=labels[prefs.language], signature=JSON.stringify([colors,prefs.theme]);
  const status=byId('themeStatus'), json=byId('themeJson');
  const read=()=>Object.fromEntries(names.map(k=>[k,byId(k).value]));
  function write(colors) { for(const name of names) byId(name).value=colors[name]; }
  function reset() {
    draft=null;
    paint(colors);
    status.textContent='';
    if(!settings) return;
    const style=getComputedStyle(document.documentElement);
    write(colors||{
      accent:style.getPropertyValue('--accent').trim(),
      background:style.getPropertyValue('--bg').trim(),
      panel:style.getPropertyValue('--surface').trim()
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
