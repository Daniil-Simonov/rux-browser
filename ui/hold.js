// Lists are drawn anew with every state. A button replaced between pressing and releasing the mouse
// loses its click, and a dragged tile stops. So a new state waits while the mouse is down.
export const LIMIT = 3000;
export function holdWhilePressed(draw, page) {
 let held = false, waiting, last, timer;
 const now = (state = waiting ?? last) => { waiting = undefined; last = state; if (state) draw(state); };
 const release = () => { clearTimeout(timer); held = false; if (waiting) now(); };
 const hold = () => { held = true; clearTimeout(timer); timer = setTimeout(release,LIMIT); };
 let dragging = false;
 page.addEventListener('pointerdown',hold,true);
 page.addEventListener('dragstart',() => { dragging = true; hold(); },true);
 // The click comes right after the release, before the timer.
 for (const name of ['pointerup','pointercancel']) page.addEventListener(name,() => setTimeout(() => { if (!dragging) release(); }),true);
 page.addEventListener('dragend',() => { dragging = false; release(); },true);
 return {
  render:state => { if (held) waiting = state; else now(state); },
  /** Draws at once what is already known: for changes made by the click itself. */
  redraw:() => now(),
  /** Draws the same again when nobody is in the middle of a click. */
  refresh:() => { if (held) waiting ??= last; else now(); }
 };
}
