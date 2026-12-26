import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  didYouMeanCandidates,
  rankExactFirst,
  relaxedPrefix,
} from './search-rank';

describe('search-rank', () => {
  it('promotes exact match above partial and prefix matches', () => {
    const items = [
      { Name: 'Dune: Part Two' },
      { Name: 'The Dune Documentary' },
      { Name: 'Dune' },
      { Name: 'Dune: Prophecy' },
    ];
    const ranked = rankExactFirst(items, 'dune', (x) => x.Name);
    assert.deepEqual(
      ranked.map((x) => x.Name),
      ['Dune', 'Dune: Part Two', 'Dune: Prophecy', 'The Dune Documentary']
    );
  });

  it('finds close "Did you mean" candidates for typos', () => {
    const pool = [
      'Breaking Bad',
      'Better Call Saul',
      'Interstellar',
      'Inception',
    ];
    const suggestions = didYouMeanCandidates('Interstelar', pool);
    assert.equal(suggestions[0], 'Interstellar');
  });

  it('relaxes multi-word and single-word queries cleanly', () => {
    assert.equal(relaxedPrefix('Breaking Badd'), 'Breaking');
    assert.equal(relaxedPrefix('Interstelar'), 'Interst');
    assert.equal(relaxedPrefix('ab'), '');
  });
});
