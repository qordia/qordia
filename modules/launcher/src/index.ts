/**
 * Qordia's launcher: a search box that finds the desk's apps, its saved workspaces and the other
 * modules' commands as the user types, and opens or runs the one they pick.
 *
 * @packageDocumentation
 */
import { type ModuleContext, type Monitor, type Placement, defineModule } from '@qordia/module';
import { type PickItem, adoptKit, failures, pickList, serially, tokenVar } from '@qordia/ui-kit';

import manifest from '../qordia-module.json';
import { english } from './strings';

type Context = ModuleContext<keyof typeof english>;

/** Something the launcher finds, with what kind of thing it is as its detail, and what picking it does. */
type Found = PickItem & { readonly run: () => Promise<unknown> };

/** Whether the launcher searches each kind of thing. */
interface Searches {
  apps: boolean;
  workspaces: boolean;
  commands: boolean;
}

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

const border = tokenVar('color.border');
const sm = tokenVar('space.sm');

const STYLE = `
html, body, main { height: 100%; }
main { box-sizing: border-box; display: flex; flex-direction: column; padding-top: ${tokenVar('space.md')};
  border: 1px solid ${border}; }
.q-launcher-search { margin: 0 ${tokenVar('space.lg')} ${sm}; padding: ${sm} 10px; border: 1px solid ${border};
  border-radius: ${tokenVar('radius.md')}; background: none; color: inherit; font: inherit; }
.q-launcher-search:focus-visible { outline: 2px solid ${tokenVar('color.focus')};
  outline-offset: 1px; }
.q-launcher-results { flex: 1; overflow: auto; }
`;

/** Where the window goes: centred across the primary monitor's work area, a fifth of the way down. */
function top(monitors: Monitor[]): Required<Placement> | undefined {
  const [primary] = monitors;
  if (primary === undefined) {
    return undefined;
  }
  const { x, y, width: across, height: down } = primary.work;
  const { width, height } = manifest.window;
  return { position: { x: x + (across - width) / 2, y: y + down / 5 }, size: { width, height } };
}

const failed = failures('the launcher');

/** What the launcher finds now, and the placeholder saying what it searched for them. */
interface Finds {
  found: Found[];
  placeholder: keyof typeof english;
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

/** Everything the launcher can find now, of what it searches: the apps, the workspaces, the commands. */
async function everything(ctx: Context): Promise<Finds> {
  const { windows, workspaces, commands, module, strings } = ctx;
  const none = (doing: string) => (error: unknown) => {
    failed(doing)(error);
    return [];
  };
  const searches = await sources(ctx);
  const [apps, saved, runnable] = await Promise.all([
    searches.apps ? windows.apps().catch(none('list the apps')) : [],
    searches.workspaces ? workspaces.list().catch(none('list the workspaces')) : [],
    searches.commands ? commands.list().catch(none('list the commands')) : [],
  ]);
  const found = [
    ...apps.map((app) => ({
      title: app.title ?? app.appId,
      detail: strings.text('app'),
      run: () => windows.open(app.appId),
    })),
    ...saved.map((workspace) => ({
      title: workspace.name,
      detail: strings.text(workspace.team ? 'teamWorkspace' : 'workspace'),
      run: () => workspaces.restore(workspace.name),
    })),
    ...runnable
      .filter((command) => command.module !== module.id)
      .map((command) => ({
        title: command.title,
        detail: strings.text('command'),
        run: () => commands.execute(command.id),
      })),
  ];
  return { found, placeholder: placeholder(searches) };
}

/** The launcher's page: the search box, what matches it, and a line about the last pick. */
class Launcher {
  readonly #ctx: Context;
  readonly #search = document.createElement('input');
  readonly #results = document.createElement('div');
  readonly #note = document.createElement('p');
  #found: Found[] = [];
  /** Whether a pick is opening or running, so a second Enter or click does not run it again. */
  #picking = false;

  constructor(ctx: Context) {
    this.#ctx = ctx;
    const { strings } = ctx;
    this.#search.type = 'search';
    this.#search.className = 'q-launcher-search';
    this.#search.setAttribute('aria-label', strings.text('search'));
    this.#search.addEventListener('input', () => {
      this.#filter();
    });
    this.#search.addEventListener('keydown', (event) => {
      // The Enter that ends an input method's composition is the input method's.
      if (event.isComposing) {
        return;
      }
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        this.#results.querySelector('button')?.focus();
      } else if (event.key === 'Enter') {
        this.#results.querySelector('button')?.click();
      }
    });
    this.#results.className = 'q-launcher-results';
    this.#note.className = 'q-muted';
    this.#note.setAttribute('role', 'status');
    const page = document.createElement('main');
    page.append(this.#search, this.#results, this.#note);
    page.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && !event.isComposing) {
        this.hide();
      }
    });
    // Like a flyout, it closes once the user goes to another window.
    globalThis.addEventListener('blur', () => {
      this.hide();
    });
    document.body.replaceChildren(page);
  }

  /** Shows the launcher, with the keyboard, over what it finds now. */
  async show(): Promise<void> {
    const { window } = this.#ctx;
    const [{ found, placeholder: says }] = await Promise.all([
      everything(this.#ctx),
      window.place(top),
    ]);
    this.#found = found;
    this.#search.placeholder = this.#ctx.strings.text(says);
    this.#search.value = '';
    this.#note.textContent = '';
    this.#filter();
    await window.show({ focus: true });
    this.#search.focus();
  }

  hide(): void {
    this.#ctx.window.hide().catch(failed('hide'));
  }

  /** Lists what matches the search box. */
  #filter(): void {
    const query = this.#search.value.trim().toLowerCase();
    const matches = this.#found.filter((found) => found.title.toLowerCase().includes(query));
    const list = pickList(matches, this.#ctx.strings.text('results'), (index) => {
      const found = matches[index];
      if (found !== undefined) {
        this.#pick(found);
      }
    });
    this.#results.replaceChildren(list);
  }

  /** Opens or runs `found`, then hides; or shows why it could not. */
  #pick(found: Found): void {
    if (this.#picking) {
      return;
    }
    this.#picking = true;
    this.#note.textContent = this.#ctx.strings.text('opening', { title: found.title });
    found
      .run()
      .then(
        () => {
          this.hide();
        },
        async (error: unknown) => {
          failed(`open ${found.title}`)(error);
          this.#note.textContent = error instanceof Error ? error.message : String(error);
          // A window that opened may have taken the keyboard, which hid the launcher.
          await this.#ctx.window.show({ focus: true });
          this.#search.focus();
        },
      )
      .catch(failed('show why'))
      .finally(() => {
        this.#picking = false;
      });
  }
}

export default defineModule({
  strings: { en: english },
  async activate(ctx) {
    adoptKit(STYLE);
    const launcher = new Launcher(ctx);
    const show = serially(() => launcher.show(), failed('show'));
    await ctx.commands.handle(`${ctx.module.id}.show`, show);
  },
});
