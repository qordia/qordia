/**
 * What `qordia theme preview` shows: each of Qordia's own modules in the states it has, in each
 * mode a desk shows. The gallery on Node.js and the frames in the browser both read it.
 */
import dock from '@qordia/dock/qordia-module.json';
import inspector from '@qordia/inspector/qordia-module.json';
import resolver from '@qordia/intent-resolver/qordia-module.json';
import launcher from '@qordia/launcher/qordia-module.json';
import type { ModuleManifest, SettingValue } from '@qordia/module';
import center from '@qordia/notification-center/qordia-module.json';
import settings from '@qordia/settings/qordia-module.json';
import type { SystemLook } from '@qordia/testing';
import type { ThemeMode } from '@qordia/theme/engine';

/** One module in one state, in a frame of `width` by `height` CSS pixels. */
export interface Scene {
  readonly id: string;
  readonly title: string;
  readonly manifest: ModuleManifest;
  readonly width: number;
  readonly height: number;
  /** What the module's settings are, where they are not as it has them by default. */
  readonly settings: Readonly<Record<string, SettingValue>>;
}

/** A mode, with the system look that has a desk show it. */
export interface PreviewMode {
  readonly id: ThemeMode;
  readonly title: string;
  readonly look: SystemLook;
}

function scene(
  id: string,
  title: string,
  manifest: object,
  width: number,
  height: number,
  settings: Scene['settings'] = {},
): Scene {
  return { id, title, manifest: manifest as ModuleManifest, width, height, settings };
}

/** An hour, so that notifications stay as the user looks. */
const STAYS = { durationSeconds: 3600 };

export const SCENES: readonly Scene[] = [
  scene('dock', 'Dock, floating', dock, 420, 52),
  scene('dock-side', 'Dock, along a side', dock, 52, 420, { position: 'left' }),
  scene('launcher', 'Launcher', launcher, 560, 400),
  scene('notifications', 'Notifications', center, 360, 260, STAYS),
  scene('history', 'Notification history', center, 360, 420, STAYS),
  scene('resolver', 'Intent resolver', resolver, 380, 340),
  scene('settings', 'Settings', settings, 760, 560),
  scene('inspector', 'Inspector', inspector, 760, 560),
];

export const MODES: readonly PreviewMode[] = [
  { id: 'light', title: 'Light', look: {} },
  { id: 'dark', title: 'Dark', look: { dark: true } },
  { id: 'high-contrast', title: 'High contrast', look: { highContrast: true } },
];
