import assert from 'node:assert/strict';
import { test } from 'node:test';
import { patchUserData } from './patch-user-data';
import { putBack, resumeState, takeOut } from './resume-list';

const item = (Id: string, ticks = 0) => ({
  Id,
  UserData: { PlaybackPositionTicks: ticks, PlayedPercentage: 40, Key: Id },
});

const list = () => ({
  Items: [item('a', 10), item('b', 20), item('c', 30)],
  TotalRecordCount: 3,
  StartIndex: 0,
});

test('takes a title out and remembers where it stood', () => {
  const { list: next, taken } = takeOut(list(), 'b');
  assert.deepEqual(
    next?.Items?.map((i) => i.Id),
    ['a', 'c']
  );
  assert.equal(next?.TotalRecordCount, 2);
  assert.equal(taken?.index, 1);
  assert.equal(taken?.item.Id, 'b');
});

test('leaves the list alone when the title is not in it', () => {
  const before = list();
  const { list: next, taken } = takeOut(before, 'z');
  assert.equal(next, before);
  assert.equal(taken, null);
  assert.deepEqual(takeOut(undefined, 'a'), { list: undefined, taken: null });
});

test('puts it back where it stood', () => {
  const { list: without, taken } = takeOut(list(), 'b');
  const back = putBack(without, taken!);
  assert.deepEqual(
    back?.Items?.map((i) => i.Id),
    ['a', 'b', 'c']
  );
  assert.equal(back?.TotalRecordCount, 3);
});

test('puts it at the end when the list got shorter meanwhile', () => {
  const { taken } = takeOut(list(), 'c');
  const back = putBack({ Items: [item('a')], TotalRecordCount: 1 }, taken!);
  assert.deepEqual(
    back?.Items?.map((i) => i.Id),
    ['a', 'c']
  );
});

test('does not add it twice once a fetch already brought it back', () => {
  const { taken } = takeOut(list(), 'b');
  const fetched = list();
  assert.equal(putBack(fetched, taken!), fetched);
});

test('the undo writes back the position the removal cleared', () => {
  const original = item('b', 20);
  const cleared = patchUserData(
    { Items: [original] },
    new Map([['b', { PlaybackPositionTicks: 0, PlayedPercentage: undefined }]])
  );
  assert.equal(cleared.Items[0].UserData.PlaybackPositionTicks, 0);
  const restored = patchUserData(
    cleared,
    new Map([['b', resumeState(original)]])
  );
  assert.deepEqual(restored.Items[0].UserData, original.UserData);
});
