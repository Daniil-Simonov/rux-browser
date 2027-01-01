import test from 'node:test';
import assert from 'node:assert/strict';
import { holdWhilePressed } from '../ui/hold.js';

test('A pressed button is not replaced before the click', async () => {
  const page = new EventTarget(), drawn = [], fire = name => page.dispatchEvent(new Event(name)), soon = () => new Promise(done => setTimeout(done, 5));
  const { render, redraw, refresh } = holdWhilePressed(state => drawn.push(state), page);
  refresh();
  render(1); fire('pointerdown'); render(2); render(3); refresh();
  assert.deepEqual(drawn, [1]);
  redraw();
  assert.deepEqual(drawn, [1, 3], 'the click itself shows the newest state at once');
  render(4); fire('pointerup');
  assert.deepEqual(drawn, [1, 3]);
  await soon();
  assert.deepEqual(drawn, [1, 3, 4]);
  fire('pointerdown'); fire('dragstart'); fire('pointercancel'); render(5);
  await soon();
  assert.deepEqual(drawn, [1, 3, 4], 'waits for the end of dragging');
  fire('dragend');
  assert.deepEqual(drawn, [1, 3, 4, 5]);
});
