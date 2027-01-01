/**
 * Write a Qordia module: code the desk runs in a window of its own, with the permissions its
 * `qordia-module.json` asks for.
 *
 * @packageDocumentation
 */
export {
  type CategoryInfo,
  type Choice,
  type ChoiceApp,
  type ChoiceProgram,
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
  type ProgramPlatform,
  type Monitor,
  type Position,
  type ProgramInfo,
  QordiaError,
  type Rect,
  type ReservedEdge,
  type SessionState,
  type SettingInfo,
  type ShortcutInfo,
  type Size,
  type StartedApp,
  type ThemeMode,
  type ThemeState,
  type WindowInfo,
} from '@qordia/protocol';
export type {
  DeskApp,
  DeskSettings,
  NewNotification,
  NotificationAction,
  Notifications,
  Placement,
  SettingValue,
  Theme,
  UserChannels,
} from '@qordia/platform';
export type { Catalogs, OwnCatalogs, Strings, Values } from '@qordia/i18n';
export type { Commands, Dock } from './commands';
export type { Inspector, ModuleAuth, ModuleContext, PartedPlacement, ThisWindow } from './context';
export { type ModuleDefinition, defineModule, runModule } from './define';
export type { ChoiceRequest, IntentChoices } from './intents';
export type { Broadcast, Interceptors, Verdict } from './interceptors';
export type { ModuleNotifications, ShownNotification } from './notifications';
export type { Settings } from './settings';
export type { ModuleState } from './state';
