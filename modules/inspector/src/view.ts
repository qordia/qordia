import type {
  ActivityEntry,
  DeskSnapshot,
  InspectedInstance,
  InspectedListener,
  InspectedModule,
  WindowInfo,
} from '@qordia/module';

import { tokenVar } from '@qordia/ui-kit';

import { Channels } from './channels';
import { type Cell, element, lines, section, table } from './dom';
import { type OwnStrings, type english, texts } from './strings';

/** The name of one of the inspector's strings. */
type Name = keyof typeof english;

const strong = tokenVar('font.weight.strong');
const xs = tokenVar('space.xs');

export const CSS = `
.q-inspector-section { padding: 0 ${tokenVar('space.lg')} ${tokenVar('space.md')}; }
.q-inspector-section h2 { margin: ${tokenVar('space.md')} 0 ${xs}; font-size: 1em; font-weight: ${strong}; }
.q-inspector-section table {
  width: 100%;
  border-collapse: collapse;
  font-size: ${tokenVar('font.size.sm')};
}
.q-inspector-section th,
.q-inspector-section td {
  padding-block: 2px;
  padding-inline: 0 ${tokenVar('space.sm')};
  text-align: start;
  vertical-align: top;
}
.q-inspector-section th { font-weight: ${strong}; color: ${tokenVar('color.textMuted')}; }
.q-inspector-section pre { margin: ${xs} 0; white-space: pre-wrap; overflow-wrap: anywhere; }
.q-inspector-lines > div { white-space: pre-line; }
`;

/**
 * The string for each kind of listener: for one that names what it takes, then for one that takes
 * anything. `userChannel` is a context listener on its instance's user channel.
 */
const LISTENERS: Record<InspectedListener['kind'] | 'userChannel', readonly [Name, Name]> = {
  context: ['contextListener', 'anyContextListener'],
  userChannel: ['userChannelListener', 'anyUserChannelListener'],
  intent: ['intentListener', 'anyIntentListener'],
  event: ['eventListener', 'anyEventListener'],
  privateChannel: ['privateChannelListener', 'anyPrivateChannelListener'],
};

/** What `heard` listens for. */
function listener(strings: OwnStrings, heard: InspectedListener): string {
  const { kind, channel, intent, event, contextTypes } = heard;
  const hearsEvents = kind === 'event' || kind === 'privateChannel';
  const any = hearsEvents ? event === null : contextTypes.length === 0;
  const [named, anything] =
    LISTENERS[kind === 'context' && channel === null ? 'userChannel' : kind];
  const types = contextTypes.join(', ');
  const values = { channel: channel ?? '', intent: intent ?? '', event: event ?? '', types };
  return strings.text(any ? anything : named, values);
}

const windowRow =
  (strings: OwnStrings) =>
  (w: WindowInfo): Cell[] => [
    w.title,
    w.appId,
    w.instanceId,
    w.channel ?? '',
    w.focused ? strings.text('yes') : '',
  ];

const moduleRow =
  (strings: OwnStrings) =>
  (m: InspectedModule): Cell[] => [
    m.id,
    m.version,
    m.permissions.join(', '),
    m.instanceId ?? '',
    strings.text(m.shown ? 'yes' : 'no'),
  ];

const instanceRow =
  (strings: OwnStrings) =>
  (i: InspectedInstance): Cell[] => [
    i.instanceId,
    i.appId,
    i.channel ?? '',
    lines(i.listeners.map((heard) => listener(strings, heard))),
  ];

const activityRow =
  (strings: OwnStrings, clock: Intl.DateTimeFormat) =>
  (a: ActivityEntry): Cell[] => [
    clock.format(a.at),
    a.instanceId ?? strings.text('desk'),
    a.what,
    a.detail,
    a.count > 1 ? strings.text('times', { count: a.count }) : '',
  ];

/** A section of the page, drawn again only when what it shows has changed. */
class Section {
  readonly #body = element('div');
  /** What it shows, as drawn last. */
  #drawn: string | undefined;

  constructor(parent: HTMLElement, heading: string) {
    parent.append(section(heading, this.#body));
  }

  /** Draws `content`, unless what it shows, `shows`, is what it drew last. */
  draw(shows: unknown, content: () => Cell[]): void {
    const drawn = JSON.stringify(shows);
    if (drawn !== this.#drawn) {
      this.#drawn = drawn;
      this.#body.replaceChildren(...content());
    }
  }
}

/**
 * The inspector's page: a section for each part of the desk, drawn again when it changes, so an
 * idle desk keeps what the user selected.
 */
export class View {
  readonly #strings: OwnStrings;
  /** Writes times as the user's locale does. */
  readonly #clock: Intl.DateTimeFormat;
  readonly #status = element('p');
  readonly #windows: Section;
  readonly #modules: Section;
  readonly #channels: Channels;
  readonly #instances: Section;
  readonly #activity: Section;

  constructor(root: HTMLElement, strings: OwnStrings) {
    this.#strings = strings;
    this.#clock = new Intl.DateTimeFormat(strings.userLocale, { timeStyle: 'medium' });
    const heading = element('h1', strings.text('heading'));
    heading.className = 'q-heading';
    this.#status.className = 'q-muted';
    root.replaceChildren(heading, this.#status);
    this.#windows = new Section(root, strings.text('windows'));
    this.#modules = new Section(root, strings.text('modules'));
    const channels = element('div');
    root.append(section(strings.text('channels'), channels));
    this.#channels = new Channels(channels, strings);
    this.#instances = new Section(root, strings.text('instances'));
    this.#activity = new Section(root, strings.text('activity'));
  }

  /** Draws `snapshot`. */
  show({ windows, modules, leftOut, channels, instances, activity }: DeskSnapshot): void {
    const strings = this.#strings;
    this.#status.textContent = strings.text('asOf', { time: this.#clock.format(Date.now()) });
    this.#windows.draw(windows, () => [
      table(
        texts(strings, ['windowTitle', 'app', 'instance', 'channel', 'focused']),
        windows.map(windowRow(strings)),
        strings.text('noWindows'),
      ),
    ]);
    this.#modules.draw([modules, leftOut], () => [
      table(
        texts(strings, ['module', 'version', 'permissions', 'instance', 'shows']),
        modules.map(moduleRow(strings)),
        strings.text('noModules'),
      ),
      ...(leftOut.length === 0 ? [] : [element('h2', strings.text('leftOut')), lines(leftOut)]),
    ]);
    this.#channels.draw(channels);
    this.#instances.draw(instances, () => [
      table(
        texts(strings, ['instance', 'app', 'channel', 'listeners']),
        instances.map(instanceRow(strings)),
        strings.text('noInstances'),
      ),
    ]);
    this.#activity.draw(activity, () => [
      table(
        [...texts(strings, ['at', 'from', 'what', 'about']), ''],
        [...activity].reverse().map(activityRow(strings, this.#clock)),
        strings.text('noActivity'),
      ),
    ]);
  }

  /** Shows why the desk could not be read, over what was read last. */
  failed(message: string): void {
    this.#status.textContent = message;
  }
}
