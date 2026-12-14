import { expect, it } from 'vitest';

import { DESKS } from './desks';
import { startDesk } from './live';

it.each(DESKS)('windows on the same channel hear each other, on $name', async (desk) => {
  const heard: string[] = [];
  const live = await startDesk(desk, (listener, row) => heard.push(`${listener}: ${row}`));
  const [first = '', second = '', third = ''] = desk.rows.map(({ id }) => id);
  expect(heard).toEqual([]);

  await live.say(first);
  expect(heard.splice(0).sort()).toEqual([
    `headline: ${first}`,
    `three: ${first}`,
    `two: ${first}`,
  ]);

  await live.join('two', 2);
  await live.say(second);
  expect(heard.splice(0).sort()).toEqual([`headline: ${second}`, `three: ${second}`]);

  await live.join('one', 3);
  await live.say(third);
  expect(heard).toEqual([]);

  // A window that the dock moves hears what is said from then on, and not what it missed.
  await live.join('three', 3);
  expect(heard).toEqual([]);
  await live.say(first);
  expect(heard).toEqual([`three: ${first}`]);
});
