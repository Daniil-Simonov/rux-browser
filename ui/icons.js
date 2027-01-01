// Line icons on a 24 by 24 grid and small pictures of sites.
const paths = {
 back:'M15 5l-7 7 7 7M8.5 12H20', forward:'M9 5l7 7-7 7M15.5 12H4', reload:'M19.5 12a7.5 7.5 0 1 1-2.2-5.3L20 9.3M20 4v5.3h-5.3',
 close:'M6 6l12 12M18 6L6 18', plus:'M12 5v14M5 12h14', minus:'M5 12h14', search:'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16.2 16.2L21 21',
 star:'M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8L3.6 9.7l5.8-.8z', more:'M12 5.5v.01M12 12v.01M12 18.5v.01',
 lock:'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3', globe:'M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17',
 warn:'M12 4l9 16H3zM12 10v4.5M12 17.3v.01', translate:'M4 6h9M8.5 4v2M11 6c-.8 4-3.5 7-7 8.5M6 9c1.3 2.6 3.2 4.4 5.5 5.5M12 20l4.2-10L20.5 20M13.5 17h5.4',
 split:'M4 5h16v14H4zM12 5v14', groups:'M4 7.5h6l2 2.5h8v9H4zM4 7.5V5h5', pin:'M9 4h6l-1 6 3.5 3.5h-11L10 10zM12 13.5V20', theme:'M12 3.5a8.5 8.5 0 1 0 0 17zM12 3.5a8.5 8.5 0 0 1 0 17',
 language:'M4 5h16v11H11l-4 4v-4H4z', puzzle:'M10 5.5a2 2 0 0 1 4 0V7h4v4h-1.5a2 2 0 0 0 0 4H18v4H6v-4.5h1.5a2 2 0 0 0 0-4H6V7h4z', download:'M12 4v11M7.5 10.5L12 15l4.5-4.5M5 19.5h14',
 history:'M4.5 12a7.5 7.5 0 1 0 2.3-5.4L4.5 9M4.5 4.5V9H9M12 8v4.5l3 2', bookmark:'M7 4h10v16l-5-4-5 4z', settings:'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4zM9 14.8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4z',
 home:'M4 11l8-7 8 7v9h-5.5v-6h-5v6H4z', book:'M12 6.5C10 5 7 4.5 4 5v13.5c3-.5 6 0 8 1.5 2-1.5 5-2 8-1.5V5c-3-.5-6 0-8 1.5zM12 6.5V20', case:'M4 8h16v11H4zM9 8V5h6v3M4 13h16', leaf:'M5 19C4 10 10 5 20 5c0 10-6 15-13 12M5 20c2-5 5-7 9-9',
 sound:'M4 10v4h3l4.5 4V6L7 10zM15 9.5a4 4 0 0 1 0 5M17.5 7a7.5 7.5 0 0 1 0 10', muted:'M4 10v4h3l4.5 4V6L7 10zM15.5 10l5 4.5M20.5 10l-5 4.5',
 full:'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5', pip:'M4 5h16v14H4zM12 12h5.5v4.5H12z', reopen:'M9 14L4.5 9.5 9 5M4.5 9.5H15a5 5 0 0 1 0 10h-4', command:'M5 6l5 6-5 6M12.5 18H19',
 exit:'M14 4H5v16h9M10 12h10.5M17 8.5l3.5 3.5-3.5 3.5', brush:'M20 4c-5 2-9 6-11 10l2.5 2.5C15.5 14.5 18.5 10 20 4zM8.5 14.5c-3 0-3 3-5 4.5 3 1.5 7 .5 7-2.5', check:'M5 12.5l4.5 4.5L19 7',
 folder:'M4 6h6l2 2.5h8V19H4z', trash:'M5 7h14M9.5 7V4.5h5V7M7 7l1 13h8l1-13', spaces:'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z', up:'M6 14.5l6-6 6 6', down:'M6 9.5l6 6 6-6',
 shield:'M12 3.5l7 2.5v5.5c0 4.2-2.8 7.3-7 9-4.2-1.7-7-4.8-7-9V6z', shieldOff:'M12 3.5l7 2.5v5.5c0 4.2-2.8 7.3-7 9-4.2-1.7-7-4.8-7-9V6zM4 4l16 16',
 mic:'M12 3.5a3 3 0 0 0-3 3V11a3 3 0 0 0 6 0V6.5a3 3 0 0 0-3-3zM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5v3', camera:'M3.5 7H15v10H3.5zM15 10.5l5.5-3v9l-5.5-3', place:'M12 21c4-4.5 6.5-7.7 6.5-11a6.5 6.5 0 0 0-13 0c0 3.3 2.5 6.5 6.5 11zM12 7.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z',
 bell:'M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15zM10 20.5h4', copy:'M8.5 8.5H20V20H8.5zM15.5 8.5V4H4v11.5h4.5',
 minimize:'M6 12.5h12', maximize:'M6.5 6.5h11v11h-11z', restore:'M6.5 9h8.5v8.5H6.5zM9 9V6.5h8.5V15H15'
};
const SVG = 'http://www.w3.org/2000/svg';

export function icon(name, filled) {
 const node = document.createElementNS(SVG,'svg'), line = document.createElementNS(SVG,'path');
 for (const [key,value] of Object.entries({viewBox:'0 0 24 24',class:'i',fill:filled?'currentColor':'none','aria-hidden':'true'})) node.setAttribute(key,value);
 line.setAttribute('d',paths[name]);
 node.append(line);
 return node;
}

/** Replaces the content of a button only when its picture changes. */
export function setIcon(node, name, filled = false) {
 const key = name + filled;
 if (node.dataset.icon === key) return;
 node.dataset.icon = key;
 node.replaceChildren(icon(name,filled));
}

const sites = {};
let version = 0;
export const iconVersion = () => version;
export function addSites(data) { Object.assign(sites,data); version++; }
export function host(url) { try { return new URL(url).host; } catch { return ''; } }

/** Letters instead of percent codes. Spaces and invisible characters stay encoded, they could hide a part of the address. */
export function readable(url) {
 return url.replace(/(%[89a-f][\da-f])+/gi,code => {
  try { const text = decodeURIComponent(code); return /[\s\p{C}\p{Z}]/u.test(text) ? code : text; } catch { return code; }
 });
}

// Tiles of well-known sites have their usual colors before the first visit.
const known = {'youtube.com':'#e6212d','vk.com':'#0077ff','telegram.org':'#2aa1dc','github.com':'#2b3137','wikipedia.org':'#5a626b','google.com':'#4285f4','yandex.ru':'#f33','ya.ru':'#f33','ok.ru':'#ee8208','mail.ru':'#0a64ff','twitch.tv':'#8a44f5','reddit.com':'#f4511e','discord.com':'#5865f2','rutube.ru':'#14191f'};

/** The picture of a site, or its first letter on a color of its own. */
export function siteIcon(url, name) {
 const site = host(url), data = sites[site];
 if (data) {
  const image = document.createElement('img');
  image.className = 'site';
  image.alt = '';
  image.draggable = false;
  image.src = data;
  return image;
 }
 const badge = document.createElement('b');
 badge.className = 'site letter';
 badge.setAttribute('aria-hidden','true');
 const text = (name || site).replace(/^(www|ru|en|web)\./,'');
 badge.textContent = [...text][0]?.toUpperCase() ?? '•';
 let hue = 0;
 for (const char of site.split('.').slice(-2).join('.')) hue = (hue * 31 + char.codePointAt(0)) % 360;
 badge.style?.setProperty('--hue',hue);
 const color = known[site.split('.').slice(-2).join('.')];
 if (color && badge.style) badge.style.background = color;
 return badge;
}
