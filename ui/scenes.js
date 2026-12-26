// Wallpapers drawn by code: sharp on any screen and a few kilobytes in size.
// Every scene is a list of [tag, attributes, children] on a 1600 by 900 canvas.
const W = 1600, H = 900;

function random(seed) {
 return () => {
  seed = seed + 0x6d2b79f5 | 0;
  let t = Math.imul(seed ^ seed >>> 15,1 | seed);
  t = t + Math.imul(t ^ t >>> 7,61 | t) ^ t;
  return ((t ^ t >>> 14) >>> 0) / 4294967296;
 };
}
const n = value => Math.round(value * 10) / 10;

/** Heights of a mountain line, made by splitting it in half again and again. */
function heights(seed, base, amp, rough = .5) {
 const next = random(seed);
 let line = [base + (next() - .5) * amp,base + (next() - .5) * amp];
 for (let step = amp; line.length < 130; step *= rough) {
  line = line.flatMap((y,i) => i ? [(y + line[i - 1]) / 2 + (next() - .5) * step,y] : [y]);
 }
 return line;
}
const at = (line, x) => {
 const place = Math.max(0,Math.min(line.length - 1.001,x / W * (line.length - 1))), i = Math.floor(place);
 return line[i] + (line[i + 1] - line[i]) * (place - i);
};
const land = (line, fill) => ['path',{fill,d:'M0 ' + H + line.map((y,i) => `L${n(i * W / (line.length - 1))} ${n(y)}`).join('') + `L${W} ${H}Z`}];
const smooth = (base, amp, length, shift) => Array.from({length:130},(_,i) => base + Math.sin(i / 129 * length + shift) * amp + Math.sin(i / 129 * length * 2.3 + shift * 2) * amp * .35);

/** A mountain range with sharp tops: the shape, its shaded sides and snow. */
function range(seed, base, high, count, fill, shade, snow, deep = .3) {
 const next = random(seed), tops = Array.from({length:count},(_,i) => ({x:(i + .15 + next() * .7) * W / count,h:high * (.5 + next() * .5),w:W / count * (.8 + next() * .5)}));
 const jag = random(seed + 1), line = Array.from({length:261},(_,i) => { const x = i * W / 260; return base - Math.max(...tops.map(t => t.h * (1 - Math.abs(x - t.x) / t.w)),0) + (jag() - .5) * high * .035; });
 for (const t of tops) line[Math.round(t.x / W * 260)] = base - t.h - high * .02;
 let dark = '', white = '';
 for (const t of tops) {
  const i = Math.round(t.x / W * 260), top = line[i], x = i * W / 260, y = at(line,x);
  if (tops.some(o => o !== t && o.h * (1 - Math.abs(x - o.x) / o.w) > t.h * .97)) continue;
  // The side away from the light, with a broken edge down the middle.
  let edge = `M${n(x)} ${n(y)}`, right = '';
  for (let k = 1; k <= 8; k++) edge += `L${n(x + (k % 2 ? 1 : -.4) * t.w * .05 * (.5 + next()))} ${n(top + (base - top) * k / 8)}`;
  for (let k = 8; k > 0; k--) { const a = x + t.w * k / 9; right += `L${n(a)} ${n(Math.max(at(line,a),top) + 1)}`; }
  dark += edge + right + 'Z';
  if (!snow) continue;
  const depth = t.h * deep, reach = t.w * deep;
  let cap = `M${n(x)} ${n(y - 1)}`;
  for (let k = 1; k <= 6; k++) { const a = x + reach * k / 6; cap += `L${n(a)} ${n(at(line,a) - 1)}`; }
  for (let k = 0; k <= 8; k++) { const a = x + reach - reach * 2 * k / 8, low = at(line,a); cap += `L${n(a)} ${n(k % 8 ? Math.max(low,top + depth * (k % 2 ? .62 : 1.05)) : low)}`; }
  for (let k = 5; k > 0; k--) { const a = x - reach * k / 6; cap += `L${n(a)} ${n(at(line,a) - 1)}`; }
  white += cap + 'Z';
 }
 return [land(line,fill),...(snow ? [['path',{d:white,fill:snow}]] : []),['path',{d:dark,fill:shade,opacity:.32}]];
}

function pine(x, y, h) {
 let d = '';
 for (let i = 0; i < 5; i++) {
  const top = y - h + i * h * .17, half = h * (.07 + i * .045), low = top + h * .3;
  d += `M${n(x)} ${n(top)}L${n(x + half)} ${n(low)}L${n(x + half * .35)} ${n(low - h * .03)}L${n(x - half * .35)} ${n(low - h * .03)}L${n(x - half)} ${n(low)}Z`;
 }
 return d + `M${n(x - h * .015)} ${n(y - h * .1)}h${n(h * .03)}v${n(h * .16)}h${n(-h * .03)}Z`;
}
function pines(seed, line, count, small, large, fill, from = 0, to = W) {
 const next = random(seed);
 let d = '';
 for (let i = 0; i < count; i++) { const x = from + (i + next()) * (to - from) / count; d += pine(x,at(line,x) + 8,small + next() * (large - small)); }
 return ['path',{d,fill}];
}
function stars(seed, count, floor, color = '#fff') {
 const next = random(seed);
 return ['g',{fill:color},Array.from({length:count},() => ['circle',{cx:n(next() * W),cy:n(next() ** 1.4 * floor),r:n(.6 + next() * 1.3),opacity:n(.3 + next() * .7)}])];
}
function birds(seed, count, x, y, color) {
 const next = random(seed);
 let d = '';
 for (let i = 0; i < count; i++) { const a = x + next() * 260, b = y + next() * 110, s = 6 + next() * 9; d += `M${n(a - s)} ${n(b - s * .4)}Q${n(a - s * .4)} ${n(b - s * .7)} ${n(a)} ${n(b)}Q${n(a + s * .4)} ${n(b - s * .7)} ${n(a + s)} ${n(b - s * .4)}`; }
 return ['path',{d,fill:'none',stroke:color,'stroke-width':2.2,'stroke-linecap':'round'}];
}
function clouds(seed, count, top, bottom, color, opacity) {
 const next = random(seed);
 return ['g',{fill:color,opacity},Array.from({length:count},() => ['ellipse',{cx:n(next() * W),cy:n(top + next() * (bottom - top)),rx:n(120 + next() * 260),ry:n(4 + next() * 11)}])];
}
function glints(seed, count, x, spread, top, color, opacity) {
 const next = random(seed);
 return ['g',{fill:color,opacity},Array.from({length:count},() => { const depth = next(), w = 14 + depth * 110 * next(); return ['rect',{x:n(x + (next() - .5) * spread * (.4 + depth) - w / 2),y:n(top + depth * (H - top)),width:n(w),height:n(1.2 + depth * 2.4),rx:2}]; })];
}
const sky = (...stops) => [
 ['defs',{},[['linearGradient',{id:'sky',x1:0,y1:0,x2:0,y2:1},stops.map(([offset,color]) => ['stop',{offset,'stop-color':color}])]]],
 ['rect',{width:W,height:H,fill:'url(#sky)'}]
];
const light = (x, y, r, glow, color) => [
 ['defs',{},[['radialGradient',{id:'glow'},[['stop',{offset:0,'stop-color':color,'stop-opacity':.75}],['stop',{offset:.4,'stop-color':color,'stop-opacity':.22}],['stop',{offset:1,'stop-color':color,'stop-opacity':0}]]]]],
 ['circle',{cx:x,cy:y,r:glow,fill:'url(#glow)'}], ['circle',{cx:x,cy:y,r,fill:color}]
];
const moon = (x, y, r, color) => ['path',{fill:color,d:`M${x} ${y - r}A${r} ${r} 0 1 0 ${x + r} ${y + r * .25}A${n(r * .82)} ${n(r * .82)} 0 1 1 ${x} ${y - r}Z`}];
const haze = (y, height, color, opacity) => [
 ['defs',{},[['linearGradient',{id:'haze' + y,x1:0,y1:0,x2:0,y2:1},[['stop',{offset:0,'stop-color':color,'stop-opacity':0}],['stop',{offset:.55,'stop-color':color,'stop-opacity':opacity}],['stop',{offset:1,'stop-color':color,'stop-opacity':0}]]]]],
 ['rect',{y,width:W,height,fill:`url(#haze${y})`}]
];

function dusk() {
 const near = smooth(772,10,7,1), front = smooth(845,20,5,3);
 return [...sky([0,'#123a5c'],[.32,'#2f7f95'],[.52,'#f2a878'],[.66,'#ff7f5a'],[1,'#b0474f']),stars(3,70,260),...light(1090,520,46,420,'#ffd9a0'),
  clouds(8,14,330,520,'#ffd3b0',.35),...range(11,650,230,6,'#5f7896','#2b4668','#ffcfb0',.28),...haze(540,200,'#ff9d74',.5),...range(5,740,190,5,'#33587a','#1c3a58'),
  ['path',{fill:'#ffb084',opacity:.75,d:'M938 742C960 756 880 764 905 778S1010 800 960 826S760 868 790 900H1040C1000 868 1110 842 1085 812S960 780 985 766S980 750 946 742Z'}],
  ['path',{fill:'#1b3855',d:'M0 780C200 740 420 742 640 770C800 790 900 800 930 830C900 850 800 860 780 900H0ZM1600 772C1420 742 1260 748 1130 776C1080 790 1100 800 1090 826C1100 850 1020 866 1050 900H1600Z'}],pines(4,near,36,40,84,'#15304a',0,700),pines(9,near,24,40,84,'#15304a',1130,W),
  land(front,'#0c1f33'),pines(21,front,9,190,400,'#091828',0,330),pines(22,front,8,170,340,'#091828',1310,W),birds(6,7,420,300,'#143650')];
}
function aurora() {
 // A curtain of light: bright along its lower edge and fading upwards.
 const curtain = (seed, y, tall, color, opacity) => {
  const next = random(seed), low = smooth(y,46,7,seed).map((v,i) => v + Math.sin(i / 129 * 23 + seed) * 14), rays = low.map((v,i) => v - tall * (.55 + .45 * Math.abs(Math.sin(i * .37 + seed)) * next()));
  const x = i => n(i * (W + 80) / 129 - 40);
  return [['defs',{},[['linearGradient',{id:'ray' + seed,x1:0,y1:0,x2:0,y2:1},[['stop',{offset:0,'stop-color':color,'stop-opacity':0}],['stop',{offset:.75,'stop-color':color,'stop-opacity':opacity}],['stop',{offset:1,'stop-color':color,'stop-opacity':0}]]]]],
   ['path',{fill:`url(#ray${seed})`,filter:'url(#soft)',d:'M' + low.map((v,i) => `${x(i)} ${n(v + 24)}`).join('L') + 'L' + rays.map((v,i) => `${x(i)} ${n(v)}`).reverse().join('L') + 'Z'}]];
 };
 return [...sky([0,'#04101f'],[.45,'#082c40'],[.72,'#13535e'],[1,'#0a2a38']),['defs',{},[['filter',{id:'soft',x:'-5%',y:'-10%',width:'110%',height:'120%'},[['feGaussianBlur',{stdDeviation:'5 9'}]]]]],
  stars(7,220,520),...curtain(4,250,330,'#a77bff',.5),...curtain(2,340,360,'#38f5ab',.8),...curtain(7,430,260,'#4fdcff',.42),...range(31,650,230,6,'#164254','#08202e','#d9fff6',.26),...haze(560,150,'#2fd6a2',.28),...range(17,700,110,7,'#0c2c3d','#061a26'),
  ['rect',{y:690,width:W,height:210,fill:'#0b3d49'}],['rect',{y:690,width:W,height:70,fill:'#2fd6a2',opacity:.2}],glints(5,150,800,1500,694,'#9dffe0',.32),
  ['path',{fill:'#06151f',d:'M0 716C160 700 330 716 430 756C520 790 560 850 700 900H0ZM1600 706C1440 696 1290 716 1200 752C1110 790 1090 850 960 900H1600Z'}],pines(12,Array(130).fill(738),15,110,250,'#06151f',0,410),pines(13,Array(130).fill(730),16,110,270,'#06151f',1230,W)];
}
function forest() {
 const layers = [['#a9c4d3',430,200,330],['#7f9fb3',520,230,380],['#547489',620,260,430],['#2c475a',735,300,520]];
 const deer = 'M0 0C-8-34-6-60 4-78C-20-80-52-78-74-84C-84-62-80-34-84 0h-8C-92-34-94-58-88-88C-86-108-70-114-50-112C-28-110-8-114 8-128L18-152C14-158 10-162 4-164C12-166 18-168 22-172C14-190-4-196-8-220C0-206 8-200 16-196C10-210 12-224 8-240C20-226 20-208 26-194L30-176L38-174C44-190 40-206 52-222C50-206 52-200 48-192C58-198 66-202 72-216C72-194 54-188 44-172L62-160L58-150L40-146C36-124 34-102 24-84C16-60 14-34 12 0Z';
 return [...sky([0,'#6f93a8'],[.45,'#c3d6de'],[1,'#8fb0c0']),...light(800,330,60,520,'#f3f7f2'),
  ...layers.flatMap(([color,y,small,large],i) => [pines(40 + i,smooth(y,24,6,i),36 - i * 6,small,large,color),land(smooth(y,24,6,i),color),...haze(y - 60 + i,190,'#d6e5ea',.42 - i * .1)]),
  land(smooth(830,16,4,1),'#0f1f2b'),['path',{d:deer,fill:'#0f1f2b',transform:'translate(1250 846) scale(1.25)'}],
  pines(60,smooth(870,8,3,0),4,560,820,'#0f1f2b',-60,260),pines(61,smooth(870,8,3,0),3,520,760,'#0f1f2b',1420,1640),birds(3,5,980,210,'#466376')];
}
function sakura() {
 const near = smooth(740,30,6,0), next = random(77);
 const bloom = Array.from({length:330},() => { const branch = next(), x = branch * 720 + (next() - .5) * 110, y = 40 + Math.sin(branch * 3) * 90 + branch * 46 + (next() - .5) * 150; return ['circle',{cx:n(x),cy:n(y),r:n(7 + next() * 15),fill:['#ffd3e4','#ffb1d0','#f78fbb','#ffe6ef'][Math.floor(next() * 4)],opacity:n(.7 + next() * .3)}]; });
 const petals = Array.from({length:46},() => ['ellipse',{cx:n(next() * W),cy:n(120 + next() * 740),rx:6,ry:3.2,fill:'#ffc4da',opacity:n(.4 + next() * .5),transform:`rotate(${n(next() * 90)} 800 450)`}]);
 const roof = (y, w) => `M${1300 - w} ${y}Q${1300 - w * .6} ${y - 6} ${1300 - w * .42} ${y - 36}H${n(1300 + w * .42)}Q${n(1300 + w * .6)} ${y - 6} ${1300 + w} ${y}Q1300 ${y - 14} ${1300 - w} ${y}ZM${n(1300 - w * .5)} ${y - 8}h${w}v52h${-w}Z`;
 return [...sky([0,'#5b4b9b'],[.4,'#b674c4'],[.68,'#ff9fbd'],[1,'#ffc9b8']),...light(980,470,54,380,'#fff0dc'),clouds(4,13,260,500,'#ffe3ee',.4),
  ...range(71,680,240,5,'#9a70b8','#5f3f8d','#ffe3ee',.3),...haze(570,190,'#ffb3cb',.55),...range(75,740,110,6,'#6f4d98','#46306f'),land(near,'#4a3273'),
  ['path',{fill:'#33204f',d:roof(560,62) + roof(612,82) + roof(664,102) + roof(716,122) + 'M1297 480h6v46h-6Z'}],pines(8,near,30,40,90,'#3a2560',700,W),land(smooth(840,14,5,2),'#2a1942'),
  ['g',{transform:'scale(.7)'},[['path',{fill:'none',stroke:'#2a1942','stroke-width':17,'stroke-linecap':'round',d:'M-20 30C140 40 220 150 400 150S620 110 760 90'}],['path',{fill:'none',stroke:'#2a1942','stroke-width':8,'stroke-linecap':'round',d:'M190 100C250 60 300 60 350 20M330 145C400 200 460 200 530 230M560 128C610 90 640 60 700 40'}],['g',{},bloom]]],['g',{},petals]];
}
function lighthouse() {
 const cliff = 'M1600 900V470C1540 455 1500 470 1450 500C1400 520 1370 560 1330 585C1300 610 1290 660 1250 690C1230 730 1200 760 1150 790C1100 830 1060 860 1000 900Z';
 return [...sky([0,'#3a1230'],[.35,'#8e2b3e'],[.58,'#ef6a3c'],[.7,'#ffb35c'],[1,'#ffb35c']),...light(470,590,74,520,'#ffe2a0'),clouds(5,18,220,560,'#ffc58a',.32),
  ['path',{fill:'#8b3346',d:'M0 626V596C60 584 110 602 170 598S260 620 300 626Z'}],['rect',{y:626,width:W,height:274,fill:'#7c2a3c'}],['rect',{y:626,width:W,height:90,fill:'#d9603f',opacity:.35}],glints(3,190,470,420,630,'#ffd08a',.75),glints(4,120,800,1500,650,'#e8764c',.3),
  ['path',{d:'M1420 334L-40 120V300Z',fill:'#ffe9b5',opacity:.13}],['path',{d:cliff,fill:'#2a0e1c'}],['path',{fill:'#3c1626',d:'M1450 500C1400 520 1370 560 1330 585C1390 575 1440 560 1500 570C1540 540 1560 520 1600 515V470C1540 455 1500 470 1450 500Z'}],
  ['path',{fill:'#f3dcc8',d:'M1408 360h38l14 142h-66Z'}],['path',{fill:'#c1453b',d:'M1404 400h46l4 34h-54ZM1398 468h60l3 34h-66Z'}],['path',{fill:'#2a0e1c',d:'M1400 352h54v9h-54ZM1408 318h38l-19-24Z'}],['rect',{x:1412,y:318,width:30,height:34,fill:'#fff2c2'}],
  ['path',{fill:'#2a0e1c',d:'M1490 500v-44l34-24 34 24v40Z'}],['rect',{x:1514,y:466,width:16,height:16,fill:'#ffcf7a'}],birds(9,9,640,280,'#4b1a2c')];
}
function winter() {
 const near = smooth(780,28,6,1);
 return [...sky([0,'#050d3a'],[.45,'#1438a0'],[.75,'#3f7be8'],[1,'#8fb8ff']),stars(12,230,560),...light(300,190,.1,200,'#a9c6ff'),moon(300,190,46,'#f4f8ff'),
  ...range(118,700,400,5,'#2f60c8','#0f2f86','#f2f7ff',.36),...haze(560,220,'#7fb0ff',.45),...range(123,770,220,7,'#1b3f98','#0c2468','#d5e4ff',.26),land(near,'#0f2766'),pines(33,near,70,44,120,'#0c1f55'),
  land(smooth(850,16,4,0),'#c3d6fb'),pines(35,smooth(862,14,4,0),7,150,330,'#081644',0,300),pines(36,smooth(862,14,4,0),9,150,350,'#081644',1240,W),
  ['g',{fill:'#fff'},Array.from({length:120},(_,i) => { const next = random(500 + i); return ['circle',{cx:n(next() * W),cy:n(next() * H),r:n(1 + next() * 2),opacity:n(.25 + next() * .5)}]; })]];
}
function city() {
 const row = (seed, base, low, high, wide, fill, lit) => { const next = random(seed); let d = '', x = -20; const windows = [];
  while (x < W) { const w = wide * (.6 + next()), h = low + next() ** 1.7 * (high - low); d += `M${n(x)} ${H}V${n(base - h)}h${n(w)}V${H}Z`; if (next() > .7) d += `M${n(x + w / 2 - 2)} ${n(base - h - 46)}h4v50h-4Z`;
   if (lit) for (let a = x + 9; a < x + w - 12; a += 17) for (let b = base - h + 14; b < base + 40; b += 22) if (next() > .62) windows.push(`M${n(a)} ${n(b)}h7v10h-7Z`);
   x += w + 3; }
  return [['path',{d,fill}],...(lit ? lit.map((color,i) => ['path',{d:windows.filter((_,k) => k % lit.length === i).join(''),fill:color,opacity:.85}]) : [])]; };
 return [...sky([0,'#0b0726'],[.45,'#3a1466'],[.7,'#c22c8f'],[.82,'#ff7a78'],[1,'#ff9a6b']),stars(15,120,380),...light(800,600,150,560,'#ff9ac0'),
  ['g',{fill:'#8a2a86',opacity:.55},[0,1,2,3,4].map(i => ['rect',{x:640,y:610 + i * 26,width:320,height:5 + i * 2}])],...row(3,740,120,330,74,'#4a1c74'),...haze(600,220,'#ff6fb0',.35),...row(8,790,130,380,92,'#271150',['#ffd37a','#ff7ad9']),...row(21,850,60,220,128,'#110827',['#7ae7ff','#ffcf70','#ff66cc'])];
}
function dunes() {
 return [...sky([0,'#7cc3d8'],[.4,'#cfe6df'],[.62,'#ffe9c4'],[1,'#ffd9a0']),...light(1160,250,58,360,'#fffbe8'),clouds(6,10,110,340,'#ffffff',.6),land(heights(140,520,70),'#e8b98c'),...haze(480,170,'#ffe9cc',.6),
  land(smooth(600,38,6,1),'#eeb478'),land(smooth(680,52,5,2.4),'#e0985a'),['path',{fill:'#f6c78e',opacity:.7,d:'M0 700C260 610 420 640 640 720C520 720 300 700 0 790Z'}],land(smooth(780,46,4,.6),'#c97843'),['path',{fill:'#e39a5f',opacity:.7,d:'M700 800C980 690 1240 720 1600 800V850C1300 780 1000 770 700 800Z'}],land(smooth(868,20,4,3),'#a85b32'),birds(4,6,360,210,'#6d8c92')];
}

// Colors of the window follow the wallpaper: accent, background, panels.
export const scenes = {
 dusk:{draw:dusk,colors:['#ff9e6d','#0d1c2c','#14293e']}, aurora:{draw:aurora,colors:['#4fe3b0','#08161f','#0e2430']},
 forest:{draw:forest,colors:['#8cc4e8','#121d26','#1a2a36']}, sakura:{draw:sakura,colors:['#ffa9ca','#22163a','#30204c']},
 lighthouse:{draw:lighthouse,colors:['#ff8f55','#1d0b14','#2c121e']}, winter:{draw:winter,colors:['#8db5ff','#0a1338','#111f52']},
 city:{draw:city,colors:['#ff74cf','#130a29','#1f1240']}, dunes:{draw:dunes,colors:['#e08a45','#fff8ec','#fdebcf'],light:true}
};

/** The wallpaper in use: with a daily change it depends on the date. */
export function backdropOf(options, date = new Date()) {
 if (options.daily) { const names = Object.keys(scenes); return names[Math.floor((date - date.getTimezoneOffset() * 60000) / 864e5) % names.length]; }
 return options.backdrop === 'own' && !options.photo ? 'plain' : options.backdrop;
}

const SVG = 'http://www.w3.org/2000/svg';
let count = 0;
export function drawScene(name) {
 // Gradients are found by id, and several scenes can be on the page at once.
 const prefix = 's' + ++count + '-';
 const build = ([tag,attributes,children = []]) => {
  const node = document.createElementNS(SVG,tag);
  for (const [key,value] of Object.entries(attributes)) node.setAttribute(key,key === 'id' ? prefix + value : String(value).replace('url(#','url(#' + prefix));
  node.append(...children.map(build));
  return node;
 };
 return build(['svg',{viewBox:`0 0 ${W} ${H}`,preserveAspectRatio:'xMidYMax slice','aria-hidden':'true'},scenes[name].draw()]);
}
