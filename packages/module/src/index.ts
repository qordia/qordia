/**
 * Write a Qordia module: code the desk runs in a window of its own, with the permissions its
 * `qordia-module.json` asks for.
 *
 * @packageDocumentation
 */
export {
  type Choice,
  type ChoiceApp,
  type ChoiceWindow,
  type ActivityEntry,
  type CommandInfo,
  type DeskSnapshot,
  type DockItemInfo,
  type InspectedChannel,
  type InspectedContext,
  type InspectedInstance,
  type InspectedListener,
  type InspectedModule,
  type ModeChoice,
  type ModuleInfo,
  type ModuleManifest,
  type Monitor,
  type Position,
  QordiaError,
  type Rect,
  type ReservedEdge,
  type SessionState,
  type Size,
  type ThemeMode,
  type ThemeState,
  type WindowInfo,
} from '@qordia/protocol';
export type {
  NewNotification,
  NotificationAction,
  Notifications,
  Placement,
  Theme,
  UserChannels,
} from '@qordia/platform';
export type { Commands, Dock } from './commands';
export type { Inspector, ModuleAuth, ModuleContext, ThisWindow } from './context';
export { type ModuleDefinition, defineModule, runModule } from './define';
export type { ChoiceRequest, IntentChoices } from './intents';
export type { Broadcast, Interceptors, Verdict } from './interceptors';
export type { ModuleNotifications, ShownNotification } from './notifications';
export type { SettingValue, Settings } from './settings';
