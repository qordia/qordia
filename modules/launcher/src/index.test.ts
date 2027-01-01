// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  type Permission,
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

/** What the launcher lists of the desk's workspaces, with one of the user's. */
const workspaces = [
  'Morning (Workspace)',
  'Save as a workspace… (Workspaces)',
  'Delete a workspace… (Workspaces)',
];

afterEach(cleanUp);

describe('the launcher', () => {
  it('lists the apps, the saved workspaces and the other modules’ commands, with the keyboard', async () => {
    const { context, show: shown } = await launching();
    await show(context);
    expect(listed()).toEqual([
      'Blotter (App)',
      'Chart (App)',
      ...workspaces,
      'Show the audit log (Command)',
      'Export the audit log (Command)',
    ]);
    expect(shown.mock.calls).toEqual([[{ focus: true }]]);
  });

  it('names its search box before it is first shown', async () => {
    await launching();
    const search = document.querySelector('.q-launcher-search');
    expect(search?.getAttribute('aria-label')).toBe('Search');
  });

  it('finds what the user types, and Enter opens the first match once and hides', async () => {
    const { context, launched, hide } = await launching();
    const search = await show(context);
    type(search, ' CHA ');
    expect(listed()).toEqual(['Chart (App)']);
    press(search, 'Enter');
    press(search, 'Enter');
    await vi.waitFor(() => {
      expect(hide).toHaveBeenCalledOnce();
    });
    expect(launched).toEqual(['chart']);
  });

  it('leaves Enter and Escape to an input method while it composes', async () => {
    const { context, launched, hide } = await launching();
    const search = await show(context);
    press(search, 'Enter', { isComposing: true });
    press(search, 'Escape', { isComposing: true });
    // As WebKit sends the Enter that ended the composition.
    // eslint-disable-next-line @typescript-eslint/no-deprecated
    press(search, 'Enter', { keyCode: 229 });
    await settle();
    expect(launched).toEqual([]);
    expect(hide).not.toHaveBeenCalled();
  });

  it('moves from the search box to the results with the down arrow', async () => {
    const { context } = await launching();
    const search = await show(context);
    press(search, 'ArrowDown');
    expect(document.activeElement).toBe(result('Blotter'));
  });

  it('hides on Escape, and once the user goes to another window', async () => {
    const { context, hide } = await launching();
    press(await show(context), 'Escape');
    expect(hide).toHaveBeenCalledOnce();
    await show(context);
    globalThis.dispatchEvent(new Event('blur'));
    expect(hide).toHaveBeenCalledTimes(2);
  });
});

describe('the launcher, as the desk grants it', () => {
  const apps = ['Blotter (App)', 'Chart (App)'];
  const commands = ['Show the audit log (Command)', 'Export the audit log (Command)'];
  it.each<[readonly Permission[], string[]]>([
    [['apps.launch'], [...workspaces, ...commands]],
    [['workspaces.manage'], [...apps, ...commands]],
    [['apps.launch', 'workspaces.manage'], commands],
  ])('lists what it may open without %j', async (withheld, expected) => {
    const logged = vi.spyOn(console, 'error');
    const { context } = await launching(withheld);
    await show(context);
    expect(listed()).toEqual(expected);
    expect(logged).not.toHaveBeenCalled();
  });
});

describe('the launcher, as its settings say', () => {
  it('searches only what they turn on, and says so in the search box', async () => {
    const { context } = await launching();
    let search = await show(context);
    expect(search.placeholder).toBe('Search apps, workspaces and commands');

    await context.settings.set('searchApps', false);
    await context.settings.set('searchWorkspaces', false);
    search = await show(context);

    expect(listed()).toEqual(['Show the audit log (Command)', 'Export the audit log (Command)']);
    expect(search.placeholder).toBe('Search commands');
  });

  it('searches nothing the desk does not grant, whatever they say', async () => {
    const { context } = await launching(['apps.launch']);
    await context.settings.set('searchCommands', false);
    const search = await show(context);
    expect(listed()).toEqual(workspaces);
    expect(search.placeholder).toBe('Search workspaces');
  });
});

describe('the launcher, in the user’s locale', () => {
  it('shows the strings the desk gives it', async () => {
    const strings = {
      fr: {
        'qordia.launcher.searchEverything': 'Chercher des applis, des espaces et des commandes',
        'qordia.launcher.app': 'Appli',
      },
    };
    const { context } = await launching([], { strings, locale: 'fr' });
    const search = await show(context);
    expect(search.placeholder).toBe('Chercher des applis, des espaces et des commandes');
    expect(listed().slice(0, 3)).toEqual([
      'Blotter (Appli)',
      'Chart (Appli)',
      'Morning (Workspace)',
    ]);
  });
});

describe('a native app in the launcher', () => {
  it('says why it cannot start', async () => {
    const details = { path: 'C:\\Tools\\risk.exe' };
    const risk = { appId: 'risk', title: 'Risk', type: 'native' as const, details };
    const { context } = await launching([], {}, [risk]);
    await show(context);
    // The test desk starts no programs.
    expect(listed()).toContainEqual(expect.stringMatching(/^Risk \(App, unavailable: .+\)$/));
  });
});

describe('what the user picks in the launcher', () => {
  it('restores a workspace and runs a command', async () => {
    const { context, launched, audited } = await launching();
    await show(context);
    expect(launched).toEqual([]);
    result('Morning').click();
    await vi.waitFor(() => {
      expect(launched).toContain('blotter');
    });
    await show(context);
    result('Show the audit log').click();
    await vi.waitFor(() => {
      expect(audited).toHaveBeenCalledOnce();
    });
  });

  it('says why a pick failed, and shows again with the keyboard', async () => {
    const { context, show: shown, hide } = await launching();
    await show(context);
    result('Export the audit log').click();
    await vi.waitFor(() => {
      expect(said()).toBe('module `acme.audit` does not handle `acme.audit.export` now');
      expect(shown).toHaveBeenCalledTimes(2);
    });
    expect(shown).toHaveBeenLastCalledWith({ focus: true });
    expect(hide).not.toHaveBeenCalled();
  });
});
