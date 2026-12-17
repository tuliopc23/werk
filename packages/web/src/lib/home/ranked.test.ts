import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isRanked } from './ranked';

test('charts, top lists, popular and trending rows are ranked', () => {
  for (const name of [
    'Popular movies',
    'Trending - Series',
    'IMDb Top 250',
    'Top 10 today',
    'Top10',
    'Top rated',
    'Most watched this week',
    'Best rated films',
    'Netflix charts',
  ]) {
    assert.equal(isRanked(name), true, name);
  }
});

test('other rows are not', () => {
  for (const name of [
    'Movies',
    'Series',
    'New releases',
    'Stopwatch',
    'Laptop picks',
    'Anime',
    'Documentaries',
    '',
    undefined,
    null,
  ]) {
    assert.equal(isRanked(name), false, String(name));
  }
});
