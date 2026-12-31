/**
 * What the launcher lists: all it finds at first, and then what it asks to save the desk as a
 * workspace, or to delete one.
 */
import type { ModuleContext } from '@qordia/module';
import { type PickItem, failures } from '@qordia/ui-kit';

import type { english } from './strings';

export type Context = ModuleContext<keyof typeof english>;

/** A saved workspace: one of the user's own, or the team's. */
type Workspace = Awaited<ReturnType<Context['workspaces']['list']>>[number];

/** Something to pick. Picking it leads to another step, or else the launcher is done and hides. */
export type Found = PickItem & {
  /** What the launcher says until that is done. */
  readonly doing?: string;
  readonly run: () => Promise<Step | undefined>;
};

/** A list the user picks from, under a box that narrows it or takes a name. */
export interface Step {
  /** What the box is for. */
  readonly asks: string;
  /** What the box holds at first, if anything. */
  readonly typed?: string;
  /** What the launcher says while the box is empty, other than how many there are to pick from. */
  readonly says?: string;
  /** The step Escape goes back to. Without one, it hides the launcher. */
  readonly back?: Step;
  /** What there is to pick from with `typed` in the box. */
  readonly list: (typed: string) => Found[];
}

/** Whether the launcher searches each kind of thing. */
interface Searches {
  apps: boolean;
  workspaces: boolean;
  commands: boolean;
}

export const failed = failures('the launcher');

/** The search box's placeholder, saying what the launcher `searches`. */
function placeholder({ apps, workspaces, commands }: Searches): keyof typeof english {
  if (apps && workspaces) {
    return commands ? 'searchEverything' : 'searchAppsAndWorkspaces';
  }
  if (apps) {
    return commands ? 'searchAppsAndCommands' : 'searchApps';
  }
  if (workspaces) {
    return commands ? 'searchWorkspacesAndCommands' : 'searchWorkspaces';
  }
  return commands ? 'searchCommands' : 'search';
}

/**
 * What the launcher's settings say it searches, of the apps, the workspaces and the commands. It
 * searches apps and workspaces only with the permissions for them.
 */
async function sources({ module, settings }: Context): Promise<Searches> {
  // A setting it cannot read is as by default, so the launcher still opens.
  const read = (name: string) =>
    settings.get<boolean>(name).catch((error: unknown) => {
      failed(`read ${name}`)(error);
      return true;
    });
  const [apps, workspaces, commands] = await Promise.all([
    read('searchApps'),
    read('searchWorkspaces'),
    read('searchCommands'),
  ]);
  return {
    apps: apps && module.permissions.includes('apps.launch'),
    workspaces: workspaces && module.permissions.includes('workspaces.manage'),
    commands,
  };
}

/** Those of `found` whose titles hold what the user `typed`. */
function holding(found: readonly Found[], typed: string): Found[] {
  const query = typed.toLowerCase();
  return found.filter(({ title }) => title.toLowerCase().includes(query));
}

/** Something that leads `to` another step. */
function leads(title: string, detail: string, to: Step): Found {
  return { title, detail, run: () => Promise.resolve(to) };
}

/**
 * The first step: everything the launcher can find now, of what it searches, the apps, the
 * workspaces with what it does with them, and the commands.
 */
export async function everything(ctx: Context): Promise<Step> {
  const { windows, workspaces, commands, module, strings } = ctx;
  const none = (doing: string) => (error: unknown) => {
    failed(doing)(error);
    return undefined;
  };
  const searches = await sources(ctx);
  const [apps = [], saved, runnable = []] = await Promise.all([
    searches.apps ? windows.apps().catch(none('list the apps')) : undefined,
    searches.workspaces ? workspaces.list().catch(none('list the workspaces')) : undefined,
    searches.commands ? commands.list().catch(none('list the commands')) : undefined,
  ]);
  const opens = (title: string, detail: string, open: () => Promise<unknown>): Found => ({
    title,
    detail,
    doing: strings.text('opening', { title }),
    run: async () => {
      await open();
      return undefined;
    },
  });
  const step: Step = {
    asks: strings.text(placeholder(searches)),
    list: (typed) => holding(found, typed),
  };
  const found = [
    ...apps.map(({ appId, title, unavailable: reason }) => {
      const detail =
        reason === undefined ? strings.text('app') : strings.text('unavailableApp', { reason });
      return opens(title ?? appId, detail, () => windows.open(appId));
    }),
    ...(saved ?? []).map(({ name, team }) =>
      opens(name, strings.text(team ? 'teamWorkspace' : 'workspace'), () =>
        workspaces.restore(name),
      ),
    ),
    // Without the list, saving could replace a workspace and not say so.
    ...(saved === undefined ? [] : managing(ctx, saved, step)),
    ...runnable
      .filter((command) => command.module !== module.id)
      .map(({ id, title }) => opens(title, strings.text('command'), () => commands.execute(id))),
  ];
  return step;
}

/** What the launcher does with the workspaces `saved`: it saves one, and deletes the user's own. */
function managing(ctx: Context, saved: readonly Workspace[], back: Step): Found[] {
  const { strings } = ctx;
  const own = saved.filter(({ team }) => !team);
  const detail = strings.text('workspaces');
  const saves = leads(strings.text('saveWorkspace'), detail, naming(ctx, saved, own, back));
  const deletes = leads(strings.text('deleteWorkspace'), detail, deleting(ctx, own, back));
  return own.length === 0 ? [saves] : [saves, deletes];
}

/** The workspace of `saved` that the user means by `typed`, in capitals or not. */
function meant(saved: readonly Workspace[], typed: string): Workspace | undefined {
  const alike = saved.filter(({ name }) => name.toLowerCase() === typed.toLowerCase());
  return alike.find(({ name }) => name === typed) ?? alike.find(({ team }) => !team) ?? alike[0];
}

/** Asks for the name to save the desk under, which may be that of a workspace in `saved`. */
function naming(
  ctx: Context,
  saved: readonly Workspace[],
  own: readonly Workspace[],
  back: Step,
): Step {
  const { strings, workspaces } = ctx;
  const saves = (typed: string, taken: Workspace | undefined): Found => {
    const name = taken?.name ?? typed;
    const over = taken?.team === true ? 'saveOwn' : 'replace';
    return {
      title: strings.text(taken === undefined ? 'save' : over, { name }),
      ...(taken?.team === true ? { detail: strings.text('hidesTeams') } : {}),
      doing: strings.text('saving', { name }),
      run: async () => {
        await workspaces.save(name);
        return { ...(await everything(ctx)), says: strings.text('saved', { name }) };
      },
    };
  };
  const step: Step = {
    asks: strings.text('nameOfWorkspace'),
    says: strings.text(own.length === 0 ? 'typeName' : 'typeOrPickName'),
    back,
    list: (typed) => {
      const taken = meant(saved, typed);
      const others = holding(fills, typed).filter(({ title }) => title !== taken?.name);
      return typed === '' ? others : [saves(typed, taken), ...others];
    },
  };
  // Picking one only fills in its name, so that replacing it takes another pick.
  const fills = own.map(({ name }) =>
    leads(name, strings.text('workspace'), { ...step, typed: name }),
  );
  return step;
}

/** Asks which of the user's `own` workspaces to delete. */
function deleting(ctx: Context, own: readonly Workspace[], back: Step): Step {
  const { strings } = ctx;
  const step: Step = {
    asks: strings.text('pickToDelete'),
    says: strings.text('pickToDelete'),
    back,
    list: (typed) => holding(found, typed),
  };
  const found = own.map(({ name }) =>
    leads(name, strings.text('workspace'), confirming(ctx, name, step)),
  );
  return step;
}

/** Asks whether to delete the workspace `name`. Keeping it comes first, where Enter picks it. */
function confirming(ctx: Context, name: string, back: Step): Step {
  const { strings, workspaces } = ctx;
  const found: Found[] = [
    { title: strings.text('keep', { name }), run: () => Promise.resolve(back) },
    {
      title: strings.text('delete', { name }),
      run: async () => {
        await workspaces.delete(name);
        return { ...(await everything(ctx)), says: strings.text('deleted', { name }) };
      },
    },
  ];
  return {
    asks: strings.text('deleteThis', { name }),
    says: strings.text('enterKeeps', { name }),
    back,
    list: (typed) => holding(found, typed),
  };
}
