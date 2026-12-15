/**
 * Qordia's notification center: shows the desk's notifications in the corner of the primary
 * monitor, newest first, and their buttons raise intents. Its history panel shows those of the
 * session that the user has not closed or acted on.
 *
 * @packageDocumentation
 */
import type { DesktopAgent } from '@finos/fdc3-standard';
import {
  type ModuleContext,
  type Monitor,
  type NotificationAction,
  type Placement,
  type SettingValue,
  type ShownNotification,
  defineModule,
} from '@qordia/module';
import { adoptKit, failures, onScaleChange, serially, tokenVar } from '@qordia/ui-kit';

import manifest from '../qordia-module.json';
import { type History, type Press, card, createHistory } from './history';
import { type OwnStrings, english } from './strings';

/** How many notifications show at once. */
const SHOWN = 3;
/** The gap between the notifications and the edges of the monitor's work area. */
const MARGIN = 12;
/** The smallest window a module may ask for. */
const LEAST = 32;

const sm = tokenVar('space.sm');
const md = tokenVar('space.md');

/**
 * The history's header keeps a background, as the history scrolls under it. What gets the keyboard
 * scrolls clear of it.
 */
const STYLE = `
:root { scroll-padding-top: 4rem; }
main { display: flex; flex-direction: column; gap: ${sm}; }
.q-history > header { position: sticky; top: 0; display: flex; align-items: center; gap: ${sm};
  padding: 0 0 ${sm}; padding-inline-end: ${md}; background: ${tokenVar('color.surface')}; }
.q-history .q-heading { flex: 1; }
.q-history ol { display: flex; flex-direction: column; gap: ${sm}; margin: 0; padding: 0 ${md} ${md};
  list-style: none; }
`;

/** Raises the intent of `action` on `notification`, with its context and metadata. */
async function raise(
  fdc3: DesktopAgent,
  notification: ShownNotification,
  action: NotificationAction,
): Promise<void> {
  const context = action.context ?? notification.context ?? null;
  await fdc3.raiseIntent(action.intent, context, action.app ?? null, null, notification.metadata);
}

/**
 * Where the window goes, as high as `content` but within the work area, in the corner `at` of the
 * primary monitor.
 */
function corner(
  monitors: Monitor[],
  content: HTMLElement,
  at: string,
): Required<Placement> | undefined {
  const [primary] = monitors;
  if (primary === undefined) {
    return undefined;
  }
  const { x, y, width: across, height: down } = primary.work;
  const { width } = manifest.window;
  const wanted = Math.ceil(content.getBoundingClientRect().height);
  const height = Math.max(LEAST, Math.min(wanted, down - 2 * MARGIN));
  const position = {
    x: at.endsWith('left') ? x + MARGIN : x + across - width - MARGIN,
    y: at.startsWith('top') ? y + MARGIN : y + down - height - MARGIN,
  };
  return { position, size: { width, height } };
}

const failed = failures('the notification center');

/** What the center uses of its module's context. */
type CenterContext = Pick<ModuleContext, 'fdc3' | 'notifications' | 'window'> & {
  strings: OwnStrings;
};

/** The center: its toasts, or its history panel, and its settings. */
class Center {
  /** How long each toast shows, in seconds. */
  seconds = manifest.contributes.settings.durationSeconds.default;
  /** Whether the operating system shows new notifications instead of toasts. */
  onSystem = false;
  /** The corner the notifications show in. */
  at = manifest.contributes.settings.position.default;
  /** Whether a toast plays the theme's sound. */
  sound = manifest.contributes.settings.sound.default;
  /** The theme's sound for a new notification, one at a time, when it has one. */
  #chime: HTMLAudioElement | undefined;
  readonly #ctx: CenterContext;
  readonly #toasts = document.createElement('main');
  readonly #history: History;
  /** Whether the window takes the keyboard when it next shows. */
  #focus = false;
  /** Whether the next fit shows the window. */
  #showDue = false;
  /**
   * Fits the window again, shown or not, as when the monitors change. One fit at a time, so a
   * change of monitors cannot fit the window to what it showed before.
   */
  readonly follow = serially(() => this.#fit(), failed('place its notifications'));
  readonly #pressing: Press = (notification, action) => {
    this.#press(notification, action);
  };

  constructor(ctx: CenterContext) {
    this.#ctx = ctx;
    this.#history = createHistory(
      {
        press: this.#pressing,
        close: () => {
          this.show(false);
        },
        changed: () => {
          this.#refresh();
        },
      },
      ctx.strings,
    );
    this.#history.panel.hidden = true;
    // Screen readers read each toast as it comes, when the user is done with what they hear.
    this.#toasts.setAttribute('aria-live', 'polite');
    document.body.replaceChildren(this.#toasts, this.#history.panel);
    // Like a flyout, the panel closes once the user goes to another window.
    globalThis.addEventListener('blur', () => {
      if (this.#open) {
        this.show(false);
      }
    });
  }

  get #open(): boolean {
    return !this.#history.panel.hidden;
  }

  /** Shows the history panel, with the keyboard, in place of the toasts, or hides it. */
  show(open: boolean): void {
    this.#history.panel.hidden = !open;
    this.#focus = open;
    this.#toasts.replaceChildren();
    this.#refresh();
  }

  /** Shows the user `notification`, and keeps it in the history. */
  add(notification: ShownNotification): void {
    this.#history.add(notification);
    if (this.#open) {
      this.#refresh();
      return;
    }
    if (!this.onSystem) {
      this.#toast(notification);
      return;
    }
    // The system shows five in ten seconds at most: a toast shows the others, and any it refuses.
    const toast = (): void => {
      this.#toast(notification);
    };
    this.#ctx.notifications.showOnSystem(notification).then(
      (shown) => {
        if (!shown) {
          toast();
        }
      },
      (error: unknown) => {
        failed('have the system show a notification')(error);
        toast();
      },
    );
  }

  /** The theme's sound for a new notification is at `url`, or it has none. */
  hear(url: string | undefined): void {
    if (this.#chime?.src !== url) {
      this.#chime = url === undefined ? undefined : new Audio(url);
    }
  }

  /** Plays the theme's sound from its start, so a burst of toasts never plays it over itself. */
  #ring(): void {
    const chime = this.#chime;
    if (this.sound && chime !== undefined) {
      chime.currentTime = 0;
      chime.play().catch(failed('play its sound'));
    }
  }

  /** Fits the window to what it shows, and shows it, as after a change to what it shows. */
  #refresh(): void {
    this.#showDue = true;
    this.follow();
  }

  /**
   * Fits the window to what it shows, and shows it if a show is due, or hides it when there is
   * nothing.
   */
  async #fit(): Promise<void> {
    const shows = this.#showDue;
    this.#showDue = false;
    const { window } = this.#ctx;
    if (!this.#open && this.#toasts.childElementCount === 0) {
      await window.hide();
      return;
    }
    const content = this.#open ? this.#history.panel : this.#toasts;
    await window.place((monitors) => corner(monitors, content, this.at));
    if (!shows) {
      return;
    }
    // Each time, as the user may have closed the window, which only hides it.
    await window.show({ focus: this.#focus });
    if (this.#focus) {
      this.#focus = false;
      this.#history.panel.focus();
    }
  }

  #toast(notification: ShownNotification): void {
    // The open history shows it.
    if (this.#open) {
      return;
    }
    const { id, app } = notification;
    const made = card(notification, app.title, this.#ctx.strings, this.#pressing, () => {
      this.#forget(id);
    });
    this.#toasts.prepend(made);
    this.#toasts.children.item(SHOWN)?.remove();
    this.#ring();
    // Once its time is up, it is only in the history.
    setTimeout(() => {
      if (made.isConnected) {
        made.remove();
        this.#refresh();
      }
    }, this.seconds * 1000);
    this.#refresh();
  }

  /** The user is done with the notification `id`: it goes from the toasts and the history. */
  #forget(id: string): void {
    this.#history.remove(id);
    this.#toasts.querySelector(`[data-id="${CSS.escape(id)}"]`)?.remove();
    this.#refresh();
  }

  #press(notification: ShownNotification, action: NotificationAction): void {
    this.#forget(notification.id);
    if (this.#open) {
      this.show(false);
    }
    raise(this.#ctx.fdc3, notification, action).catch(failed(`raise ${action.intent}`));
  }
}

export default defineModule({
  strings: { en: english },
  async activate(ctx) {
    adoptKit(STYLE);
    const center = new Center(ctx);
    const settings: Record<string, (value: SettingValue) => void> = {
      durationSeconds: (value) => {
        center.seconds = Number(value);
      },
      toasts: (value) => {
        center.onSystem = value === 'os';
      },
      position: (value) => {
        center.at = String(value);
        center.follow();
      },
      sound: (value) => {
        center.sound = value === true;
      },
    };
    // Heard before read, so no change made while the center starts is missed.
    await Promise.all(
      Object.entries(settings).map(async ([name, set]) => {
        await ctx.settings.onChange(name, set);
        set(await ctx.settings.get(name));
      }),
    );
    // A window that moves to a monitor of another scale was sized at the old one, and its corner
    // moves as the monitors change.
    onScaleChange(center.follow);
    await ctx.window.onMonitorsChange(center.follow);
    await ctx.theme
      .subscribe(({ theme }) => {
        center.hear(theme.notificationSound);
      })
      .catch(failed("hear the theme's sound"));
    await ctx.commands.handle(`${ctx.module.id}.history`, () => {
      center.show(true);
    });
    await ctx.notifications.onCreated((notification) => {
      center.add(notification);
    });
  },
});
