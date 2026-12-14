import assert from 'node:assert/strict';
import { test } from 'node:test';
import { noteSectionPage, sectionPage, sectionStart } from './sections';

test('pages belong to their group, sub-pages included', () => {
  assert.deepEqual(sectionPage('/sports/soccer/eng.1/match/1'), {
    section: 'live',
    root: '/sports',
  });
  assert.deepEqual(sectionPage('/history'), {
    section: 'library',
    root: '/history',
  });
  assert.equal(sectionPage('/'), null);
  assert.equal(sectionPage('/livestock'), null);
});

test("a group's entry opens the page seen last, while it is offered", () => {
  assert.equal(
    sectionStart('library', ['/favourites', '/history']),
    '/favourites'
  );
  noteSectionPage('/history');
  assert.equal(
    sectionStart('library', ['/favourites', '/history']),
    '/history'
  );
  noteSectionPage('/sports/soccer/eng.1');
  assert.equal(sectionStart('live', ['/live', '/sports']), '/sports');
  // Sports turned off since.
  assert.equal(sectionStart('live', ['/live']), '/live');
  noteSectionPage('/');
  assert.equal(
    sectionStart('library', ['/favourites', '/history']),
    '/history'
  );
});
