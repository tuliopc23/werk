import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  arrangeRows,
  canMove,
  DEFAULT_LAYOUT,
  formatLayout,
  moveRow,
  parseLayout,
  saveRows,
  setHidden,
  setPinned,
  shownRows,
} from './layout';

const OFFERED = ['resume', 'next-up', 'live', 'upcoming', 'view:a', 'view:b'];

test('the built-in home is the offered order, and saves as nothing', () => {
  assert.deepEqual(shownRows(OFFERED, DEFAULT_LAYOUT), OFFERED);
  assert.equal(formatLayout(DEFAULT_LAYOUT), undefined);
  assert.deepEqual(parseLayout(undefined), DEFAULT_LAYOUT);
});

test('a layout round-trips through its text', () => {
  const layout = parseLayout('view:b,+live,resume,-upcoming');
  assert.deepEqual(layout, {
    order: ['view:b', 'live', 'resume', 'upcoming'],
    pinned: ['live'],
    hidden: ['upcoming'],
  });
  assert.equal(formatLayout(layout), 'view:b,+live,resume,-upcoming');
});

test('pinned rows come first, hidden rows are left out', () => {
  const layout = parseLayout('view:b,+live,resume,-upcoming');
  assert.deepEqual(shownRows(OFFERED, layout), [
    'live',
    'view:b',
    'resume',
    'next-up',
    'view:a',
  ]);
});

test('a row the layout does not know takes its place beside its neighbours', () => {
  const layout = parseLayout('view:a,resume,upcoming');
  // next-up follows resume, live follows it; view:b follows view:a.
  assert.deepEqual(shownRows(OFFERED, layout), [
    'view:a',
    'view:b',
    'resume',
    'next-up',
    'live',
    'upcoming',
  ]);
  // Nothing above it in the built-in order puts it at the top.
  assert.deepEqual(shownRows(['new', 'resume'], parseLayout('resume')), [
    'new',
    'resume',
  ]);
});

test('rows are moved within their group only', () => {
  const rows = arrangeRows(
    OFFERED,
    parseLayout('+live,resume,next-up,upcoming,view:a,view:b')
  );
  assert.equal(canMove(rows, 'resume', -1), false);
  assert.deepEqual(moveRow(rows, 'resume', -1), rows);
  const down = moveRow(rows, 'resume', 1);
  assert.deepEqual(
    down.map((r) => r.id),
    ['live', 'next-up', 'resume', 'upcoming', 'view:a', 'view:b']
  );
  assert.equal(canMove(down, 'view:b', 1), false);
});

test('pinning shows a row, hiding unpins it', () => {
  let rows = arrangeRows(OFFERED, parseLayout('-view:a'));
  rows = setPinned(rows, 'view:a', true);
  assert.deepEqual(rows[0], { id: 'view:a', pinned: true, hidden: false });
  rows = setPinned(rows, 'upcoming', true);
  assert.deepEqual(
    rows.slice(0, 2).map((r) => r.id),
    ['view:a', 'upcoming']
  );
  rows = setHidden(rows, 'view:a', true);
  assert.deepEqual(rows[0].id, 'upcoming');
  assert.deepEqual(rows[1], { id: 'view:a', pinned: false, hidden: true });
});

test('rows not on offer keep their places when the editor saves', () => {
  const before = parseLayout('resume,+next-up,live,view:gone,upcoming');
  // Next up is merged and live TV is off, so the editor has neither.
  const rows = arrangeRows(['resume', 'upcoming', 'view:a'], before);
  const saved = saveRows(
    moveRow(rows, 'upcoming', -1),
    before,
    (id) => id !== 'view:gone'
  );
  assert.equal(formatLayout(saved), 'upcoming,resume,+next-up,live,view:a');
  // Next up is still pinned once it is back.
  assert.deepEqual(shownRows(['resume', 'next-up', 'upcoming'], saved), [
    'next-up',
    'upcoming',
    'resume',
  ]);
});

test('the old sports row reads as live, which it joined', () => {
  assert.deepEqual(parseLayout('resume,-sports,view:a'), {
    order: ['resume', 'live', 'view:a'],
    pinned: [],
    hidden: ['live'],
  });
  // Where both were placed, the first place stands.
  assert.deepEqual(parseLayout('+live,resume,sports').order, [
    'live',
    'resume',
  ]);
});
