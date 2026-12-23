import { expect, it } from 'vitest';

import { DESKS, LISTED, TOOLS } from './desks';
import { startDesk } from './live';

it.each(DESKS)('windows on the same channel hear each other, on $name', async (desk) => {
  const heard: string[] = [];
  const live = await startDesk(desk, (listener, { context }) =>
    heard.push(`${listener}: ${String(context.name)}`),
  );
  const [first = '', second = '', third = ''] = desk.rows.map(({ id }) => id);
  const { first: opened } = desk;
  expect(heard.splice(0).sort()).toEqual([`page: ${opened}`, `three: ${opened}`, `two: ${opened}`]);

  await live.say(first);
  expect(heard.splice(0).sort()).toEqual([`page: ${first}`, `three: ${first}`, `two: ${first}`]);

  await live.join('two', 2);
  await live.say(second);
  expect(heard.splice(0).sort()).toEqual([`page: ${second}`, `three: ${second}`]);

  await live.join('one', 3);
  await live.say(third);
  expect(heard).toEqual([]);

  // A window that the dock moves hears what is said from then on, and not what it missed.
  await live.join('three', 3);
  expect(heard).toEqual([]);
  await live.say(first);
  expect(heard).toEqual([`three: ${first}`]);
});

it('answers the agent as a desk does: what it may read, and why not the rest', async () => {
  const live = await startDesk(DESKS[0], () => undefined);
  expect((await live.ask('get_context')).text).toContain(DESKS[0].first);
  await live.say('Mill Vets');
  const answers = await Promise.all(TOOLS.map(({ name }) => live.ask(name)));

  expect(answers.map(({ tool, refused }) => [tool, refused])).toEqual([
    ['get_context', false],
    ['find_apps', false],
    ['open_app', true],
    ['list_windows', true],
  ]);
  const [context, , change, unlisted] = answers.map(({ text }) => text);
  expect(context).toContain('Mill Vets');
  expect(change).toContain("the tool needs the user's approval");
  expect(unlisted).toContain('`agent.tools`');
  expect(LISTED).not.toContain('list_windows');
});
