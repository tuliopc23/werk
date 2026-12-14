import assert from 'node:assert/strict';
import { test } from 'node:test';
import { patchUserData } from './patch-user-data';

const changes = new Map([['b', { Played: true }]]);
const item = (Id: string) => ({ Id, UserData: { IsFavorite: true } });

test('merges into an item without dropping what it had', () => {
  assert.deepEqual(patchUserData(item('b'), changes).UserData, {
    IsFavorite: true,
    Played: true,
  });
});

test('finds the item in pages of lists and keeps the rest untouched', () => {
  const data = {
    pages: [{ Items: [item('a')] }, { Items: [item('b'), item('c')] }],
    pageParams: [0, 1],
  };
  const patched = patchUserData(data, changes);
  assert.equal(patched.pages[0], data.pages[0]);
  assert.equal(patched.pages[1].Items[1], data.pages[1].Items[1]);
  assert.equal(
    (patched.pages[1].Items[0].UserData as { Played?: boolean }).Played,
    true
  );
});

test('hands back the same object when the item is not there', () => {
  const data = { Items: [item('a')] };
  assert.equal(patchUserData(data, changes), data);
  assert.equal(patchUserData(undefined, changes), undefined);
});
