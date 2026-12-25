// @vitest-environment happy-dom
import type { ModuleContext } from '@qordia/module';
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  cleanUp,
  launching,
  listed,
  press,
  result,
  said,
  settle,
  show,
  type,
} from './launching.fixture';

/** Shows the launcher and picks what it does with workspaces that is titled `title`. */
async function picking(context: ModuleContext, title: string): Promise<HTMLInputElement> {
  const search = await show(context);
  result(title).click();
  await vi.waitFor(() => {
    expect(search.placeholder).not.toMatch(/^Search/);
  });
  return search;
}

const saving = (context: ModuleContext) => picking(context, 'Save as a workspace…');
const deleting = (context: ModuleContext) => picking(context, 'Delete a workspace…');

const says = (text: string) =>
  vi.waitFor(() => {
    expect(said()).toBe(text);
  });

afterEach(cleanUp);

describe('saving the desk in the launcher', () => {
  it('saves it under the name the user types, and stays to say so', async () => {
    const { context, hide } = await launching();
    const search = await show(context);
    type(search, 'save');
    press(search, 'Enter');
    await says('Type a name, or pick the workspace to replace');
    expect(search.placeholder).toBe('Name of the workspace');
    expect(search.getAttribute('aria-label')).toBe('Name of the workspace');
    expect(listed()).toEqual(['Morning (Workspace)']);

    type(search, ' Evening ');
    expect(listed()).toEqual(['Save “Evening”']);
    expect(said()).toBe('Enter: Save “Evening”');
    press(search, 'Enter');
    expect(said()).toBe('Saving “Evening”…');
    await says('Saved “Evening”');
    expect(listed()).toContain('Evening (Workspace)');
    expect(document.activeElement).toBe(search);
    expect(hide).not.toHaveBeenCalled();
  });

  it('replaces a workspace only once the user has picked it and then to replace it', async () => {
    const { context } = await launching();
    const save = vi.spyOn(context.workspaces, 'save');
    const search = await saving(context);
    result('Morning').click();
    await says('Enter: Replace “Morning”');
    expect(search.value).toBe('Morning');
    expect(listed()).toEqual(['Replace “Morning”']);
    expect(save).not.toHaveBeenCalled();
    press(search, 'Enter');
    await says('Saved “Morning”');
    expect(save.mock.calls).toEqual([['Morning']]);
  });

  it.each([
    ['MORNING', 'Replace “Morning”', 'Morning'],
    ['morning', 'Replace “morning”', 'morning'],
    ['limits', 'Save your own “Limits” (You then see yours in place of the team’s)', 'Limits'],
    ['Morn', 'Save “Morn”', 'Morn'],
  ])('takes %s for the workspace of that name, in capitals or not', async (typed, row, name) => {
    const { context } = await launching();
    const saved = ['Limits', 'Morning', 'morning'];
    vi.spyOn(context.workspaces, 'list').mockResolvedValue(
      saved.map((at) => ({ name: at, team: at === 'Limits', default: false })),
    );
    const save = vi.spyOn(context.workspaces, 'save').mockResolvedValue();
    const search = await saving(context);
    type(search, typed);
    expect(listed()[0]).toBe(row);
    press(search, 'Enter');
    await says(`Saved “${name}”`);
    expect(save.mock.calls).toEqual([[name]]);
  });
});

describe('when the launcher does not save the desk', () => {
  it('says why it could not, and keeps the name', async () => {
    const { context, blotter } = await launching();
    vi.spyOn(console, 'error').mockReturnValue();
    const { instanceId } = await blotter.windows.current();
    await blotter.windows.close(instanceId);
    const search = await saving(context);
    type(search, 'Evening');
    press(search, 'Enter');
    await says('no window is open, so there is nothing to save');
    expect(search.value).toBe('Evening');
    expect(listed()).toEqual(['Save “Evening”']);
  });

  it('is not offered when the workspaces cannot be listed, as it could replace one', async () => {
    const { context } = await launching();
    vi.spyOn(console, 'error').mockReturnValue();
    vi.spyOn(context.workspaces, 'list').mockRejectedValue(new Error('offline'));
    const search = await show(context);
    type(search, 'workspace');
    expect(listed()).toEqual([]);
  });

  it('goes on when the user leaves, and shows that when they are back', async () => {
    const { context, hide } = await launching();
    const search = await saving(context);
    type(search, 'Evening');
    press(search, 'Enter');
    press(search, 'Escape');
    expect(hide).toHaveBeenCalledOnce();
    await show(context);
    expect([search.value, said()]).toEqual(['Evening', 'Saving “Evening”…']);
    await says('Saved “Evening”');
    expect(listed()).toContain('Evening (Workspace)');
    expect(hide).toHaveBeenCalledOnce();
  });
});

describe('deleting a workspace in the launcher', () => {
  it('asks first, where Enter keeps it', async () => {
    const { context } = await launching();
    const search = await deleting(context);
    expect(said()).toBe('Pick the workspace to delete');
    press(search, 'Enter');
    await says('Delete “Morning”? Enter keeps it.');
    expect(listed()).toEqual(['Keep “Morning”', 'Delete “Morning”']);
    press(search, 'Enter');
    await says('Pick the workspace to delete');
    expect(await context.workspaces.list()).toHaveLength(1);

    result('Morning').click();
    await says('Delete “Morning”? Enter keeps it.');
    result('Delete “Morning”').click();
    await says('Deleted “Morning”');
    expect(await context.workspaces.list()).toEqual([]);
    type(search, 'workspace');
    expect(listed()).toEqual(['Save as a workspace… (Workspaces)']);
  });

  it('lists only the user’s own', async () => {
    const { context } = await launching();
    vi.spyOn(context.workspaces, 'list').mockResolvedValue([
      { name: 'Limits', team: true, default: false },
      { name: 'Morning', team: false, default: false },
    ]);
    await deleting(context);
    expect(listed()).toEqual(['Morning (Workspace)']);
  });
});

describe('the steps of the launcher', () => {
  it('go back one at a time with Escape, which then hides it', async () => {
    const { context, hide } = await launching();
    const search = await deleting(context);
    result('Morning').click();
    await says('Delete “Morning”? Enter keeps it.');
    press(search, 'Escape');
    expect(said()).toBe('Pick the workspace to delete');
    press(search, 'Escape');
    expect(search.placeholder).toBe('Search apps, workspaces and commands');
    expect(hide).not.toHaveBeenCalled();
    press(search, 'Escape');
    expect(hide).toHaveBeenCalledOnce();
  });

  it('do not take the Enter or the click that led to them', async () => {
    const { context } = await launching();
    const search = await deleting(context);
    press(search, 'Enter', { repeat: true });
    const second = new MouseEvent('click', { bubbles: true, detail: 2 });
    result('Morning').dispatchEvent(second);
    await settle();
    expect(listed()).toEqual(['Morning (Workspace)']);
  });
});
