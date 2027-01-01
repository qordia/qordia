/**
 * What Qordia adds to FDC3: the desk's windows, its events, its user's sign-in, state that apps keep,
 * workspaces, notifications, putting windows on user channels, the app's own manifest entry, the
 * desk's look, its settings, the tools of its agents, and their way to models and MCP servers.
 *
 * @packageDocumentation
 */
import { connection } from '@qordia/protocol';

import { createPlatform } from './platform';

export {
  type AgentTool,
  type App,
  type ErrorCode,
  type GatewayEndpoint,
  type ModeChoice,
  type PlatformError,
  type Position,
  type ProgramInfo,
  QordiaError,
  type SessionState,
  type SettingInfo,
  type ShortcutInfo,
  type StateScope,
  type Size,
  type SnapTo,
  type StartedApp,
  type ThemeMode,
  type ThemeState,
  type User,
  type WindowEvent,
  type WindowInfo,
  type WindowSide,
  type WindowState,
  type WorkspaceInfo,
} from '@qordia/protocol';
export type { CallOptions, ThisAgent } from './agent';
export type { ThisApp } from './app';
export type { Auth } from './auth';
export type { UserChannels } from './channels';
export type { Events } from './events';
export type { Gateway } from './gateway';
export type { NewNotification, NotificationAction, Notifications } from './notifications';
export { type Platform, createPlatform } from './platform';
export type { DeskSettings, SettingValue } from './settings';
export type { SetOptions, State, StateOptions } from './state';
export type { Theme } from './theme';
export type { DeskApp, OpenOptions, Placement, Windows } from './windows';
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
  gateway,
} = createPlatform(connection);
