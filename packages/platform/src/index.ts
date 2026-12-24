/**
 * What Qordia adds to FDC3: the desk's windows, its events, its user's sign-in, state that apps keep,
 * workspaces, notifications, putting windows on user channels, the app's own manifest entry, the
 * desk's look, its settings, and the tools of its agents.
 *
 * @packageDocumentation
 */
import { connection } from '@qordia/protocol';

import { createPlatform } from './platform';

export {
  type AgentTool,
  type App,
  type ErrorCode,
  type ModeChoice,
  type PlatformError,
  type Position,
  QordiaError,
  type SessionState,
  type SettingInfo,
  type ShortcutInfo,
  type StateScope,
  type Size,
  type ThemeMode,
  type ThemeState,
  type User,
  type WindowEvent,
  type WindowInfo,
  type WorkspaceInfo,
} from '@qordia/protocol';
export type { CallOptions, ThisAgent } from './agent';
export type { ThisApp } from './app';
export type { Auth } from './auth';
export type { UserChannels } from './channels';
export type { Events } from './events';
export type { NewNotification, NotificationAction, Notifications } from './notifications';
export { type Platform, createPlatform } from './platform';
export type { DeskSettings, SettingValue } from './settings';
export type { SetOptions, State, StateOptions } from './state';
export type { Theme } from './theme';
export type { Placement, Windows } from './windows';
export type { PublishOptions, Workspaces } from './workspaces';

export const {
  windows,
  events,
  app,
  auth,
  state,
  workspaces,
  notifications,
  channels,
  theme,
  settings,
  agent,
} = createPlatform(connection);
