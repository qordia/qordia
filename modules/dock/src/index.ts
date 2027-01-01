/**
 * Qordia's dock: a bar along an edge of the primary monitor, or floating. It opens the desk's apps,
 * which the user can pin, from a menu by category too, marks those that are open and brings their
 * windows to the front, can put windows and programs on other user channels, runs the buttons the desk's modules
 * contribute, signs the user out on a desk they sign in to, and can keep its edge of the screen, so
 * windows maximise beside it, or hide beyond it.
 *
 * @packageDocumentation
 */
import { type DockItemInfo, defineModule } from '@qordia/module';
import { adoptKit, onScaleChange } from '@qordia/ui-kit';

import { PINS, appButtons } from './apps';
import { grip } from './grip';
import { type Bar, PLACING, SETTINGS } from './look';
import { MENU_CSS } from './menu';
import { CSS, group, signOutTile, tile } from './parts';
import { failed, placeLeft, placement } from './placement';
import { type Context, english } from './strings';
import { STEP } from './unfold';

/** The events after which the dock lists the open windows again. */
const CHANGES = ['app.launched', 'app.closed', 'window.channelChanged'] as const;

/**
 * Calls `changed` as the screen or its work area changes, where the page hears it: WebView2 does,
 * as the Window Management API has it, and WebKit does not.
 */
function onScreenChange(changed: () => void): void {
  if ('onchange' in screen) {
    (screen as unknown as EventTarget).addEventListener('change', changed);
  }
}

/** A tile for each dock item of the desk's modules, which runs its command. */
function itemTiles({ commands, strings }: Context, items: readonly DockItemInfo[]): HTMLElement {
  const tiles = group(strings.text('tools'));
  for (const { title, icon, command } of items) {
    const run = (): void => {
      commands.execute(command).catch(failed(`run ${command}`));
    };
    tiles.append(tile(title, icon === undefined ? undefined : [{ src: icon }], run));
  }
  return tiles;
}

/**
 * The dock's bar, with only the parts the desk granted it the permissions for. The open windows and the
 * programs are listed again as they change.
 */
async function barOf(ctx: Context): Promise<Bar> {
  const { module, fdc3, windows, dock, auth, events, state, strings } = ctx;
  const granted = (permission: (typeof module.permissions)[number]) =>
    module.permissions.includes(permission);
  const launches = granted('apps.launch');
  const manages = granted('windows.manage');
  const [apps, categories, channels, items, session] = await Promise.all([
    launches ? windows.apps() : [],
    launches ? dock.categories() : [],
    manages ? fdc3.getUserChannels() : [],
    dock.items(),
    granted('auth.signOut') ? auth.getSession() : null,
  ]);
  const picks = granted('channels.manage');
  // The desk may give the menu's button an icon. The dock has that button itself, before the others.
  const own = items.find(({ id }) => id === `${module.id}.menu`);
  const menuIcon = own?.icon;
  const buttons = appButtons(ctx, { apps, categories, menuIcon, channels, picks });
  if (launches) {
    // Before the dock shows, so that no button moves.
    await state.subscribe(PINS, buttons.pins).catch(failed('read the pinned apps'));
  }
  if (manages) {
    await Promise.all(CHANGES.map((type) => events.on(type, buttons.refresh)));
    if (picks) {
      await ctx.channels.onProgramsChange(buttons.refresh);
    }
    buttons.refresh();
  }
  const tools = itemTiles(
    ctx,
    items.filter((item) => item !== own),
  );
  const main = document.createElement('main');
  main.append(buttons.menu.opener, buttons.element, tools);
  if (session !== null) {
    main.append(
      signOutTile(strings, () => {
        auth.signOut().catch(failed('sign out'));
      }),
    );
  }
  return { main, apps: buttons, tools };
}

export default defineModule({
  strings: { en: english },
  async activate(ctx) {
    adoptKit(CSS + MENU_CSS);
    const { module, settings, window, commands, strings } = ctx;
    const [bar, left] = await Promise.all([barOf(ctx), placeLeft(ctx)]);
    const { menu } = bar.apps;
    document.body.replaceChildren(bar.main, menu.panel);
    const { settle, arrange, enter, relook, relayOut, movable } = placement(ctx, bar, left);
    bar.main.prepend(grip(strings, movable));
    // Listening before the dock first reads its settings, so it misses no change.
    const placing: readonly string[] = PLACING;
    await Promise.all(
      SETTINGS.map((name) => settings.onChange(name, placing.includes(name) ? relook : relayOut)),
    );
    arrange();
    menu.panel.addEventListener('toggle', settle);
    // A floating dock is as long as its buttons need, which come and go, and its window may be wider
    // while its menu is open. The bar of one along an edge always fits its window.
    const { main } = bar;
    new ResizeObserver(() => {
      const spare = globalThis.innerWidth - main.offsetWidth;
      if (!menu.panel.hidden || spare < 0 || spare > STEP) {
        settle();
      }
    }).observe(main);
    // A dock that keeps no strip places itself again, shown or not, as its window moves to a
    // monitor of another scale, which sized it at the old one, or the monitors change: at once
    // where the page hears the screen change, and once the desk says they settled. The desk moves
    // one that keeps its strip.
    onScaleChange(settle);
    onScreenChange(settle);
    await window.onMonitorsChange(settle);
    // The way back after the user closes or minimises the dock, which has no taskbar button, and
    // the way to it by keyboard.
    await commands.handle(`${module.id}.show`, enter);
    await commands.handle(`${module.id}.open-menu`, () => {
      enter();
      menu.enter();
    });
  },
});
