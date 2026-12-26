import type { Channel } from '@finos/fdc3-standard';
import type { WindowInfo } from '@qordia/module';

import { group, labelled } from './parts';
import type { OwnStrings } from './strings';

/** What the dock does when the user presses a window's channel, or one of those to put it on. */
export interface ChannelActions {
  /**
   * Shows the user channels to put the window on, or hides them; `undefined` when the dock may
   * not put windows on channels.
   */
  toggle: ((instanceId: string) => void) | undefined;
  /** Puts the window on the user channel `channelId`, or on none. */
  join: (instanceId: string, channelId: string | null) => void;
}

/**
 * The user channel of `window`, named `title`: a swatch that shows the channels to put it on if the
 * dock may. When `expanded`, those follow, as swatches with `data-channel` set. Each button's
 * `data-key` finds it again after the dock redraws.
 */
export function channelPicker(
  strings: OwnStrings,
  { instanceId, channel }: WindowInfo,
  title: string,
  channels: readonly Channel[],
  expanded: boolean,
  { toggle, join }: ChannelActions,
): HTMLElement[] {
  const current = channels.find(({ id }) => id === channel);
  if (toggle === undefined) {
    return [swatch(current, onChannel(strings, title, current))];
  }
  const name =
    current === undefined
      ? strings.text('changeNoChannel', { window: title })
      : strings.text('changeChannel', { window: title, channel: nameOf(current) });
  const picker = swatch(current, name, () => {
    toggle(instanceId);
  });
  picker.setAttribute('aria-expanded', String(expanded));
  picker.dataset['key'] = `${instanceId} channel`;
  if (!expanded) {
    return [picker];
  }
  const row = group(strings.text('userChannels'), 'q-dock-channels');
  for (const choice of [undefined, ...channels]) {
    const id = choice?.id ?? null;
    const made = swatch(choice, choice ? nameOf(choice) : strings.text('noChannel'), () => {
      join(instanceId, id);
    });
    made.dataset['key'] = `${instanceId} ${String(id)}`;
    made.dataset['channel'] = id ?? '';
    made.setAttribute('aria-pressed', String(id === channel));
    row.append(made);
  }
  return [picker, row];
}

/** What says that the window named `title` is on `channel`, or on none. */
export function onChannel(
  strings: OwnStrings,
  title: string,
  channel: Channel | undefined,
): string {
  return channel === undefined
    ? strings.text('onNoChannel', { window: title })
    : strings.text('onChannel', { window: title, channel: nameOf(channel) });
}

/** Has `made` show the colour and the glyph of `channel`, or neither for none. */
export function paint(made: HTMLElement, channel: Channel | undefined): void {
  const { color, glyph = '' } = channel?.displayMetadata ?? {};
  if (color !== undefined) {
    made.style.setProperty('--dock-swatch', color);
  }
  made.dataset['glyph'] = glyph;
}

/** A round button named `label` that shows `channel`, or without `onClick` a round picture. */
function swatch(channel: Channel | undefined, label: string, onClick?: () => void): HTMLElement {
  const made =
    onClick === undefined ? picture(label) : labelled('q-flat q-dock-swatch', label, onClick);
  paint(made, channel);
  return made;
}

/** A picture of class `q-dock-swatch`, named `label` for people and screen readers. */
function picture(label: string): HTMLElement {
  const made = document.createElement('span');
  made.className = 'q-dock-swatch';
  made.title = label;
  made.setAttribute('role', 'img');
  made.setAttribute('aria-label', label);
  return made;
}

/** The channel's name for people. */
function nameOf(channel: Channel): string {
  return channel.displayMetadata?.name ?? channel.id;
}
