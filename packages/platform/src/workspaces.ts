import type { Connection, WorkspaceInfo } from '@qordia/protocol';

/** Whose a published workspace is. */
export interface PublishOptions {
  /** The role, from the desk's `auth.roles.grants`, whose users it is for. Everyone by default. */
  readonly role?: string;
}

/**
 * The desk's windows, with their places, channels and state, saved under a name. Every call needs
 * the `workspaces.manage` permission, but for `publish` and `unpublish`, which need
 * `workspaces.publish`.
 */
export interface Workspaces {
  /** Saves the desk as it is as `name`, over any workspace the user has there. */
  save(name: string): Promise<void>;
  /** Closes every window, this one too, and opens those of `name`. */
  restore(name: string): Promise<void>;
  /** The user's workspaces and the team's, by name. */
  list(): Promise<WorkspaceInfo[]>;
  /** Deletes the user's workspace `name`. The team's stay. */
  delete(name: string): Promise<void>;
  /** Chooses what the desk opens with when it has no last session: `name`, or nothing for `null`. */
  setDefault(name: string | null): Promise<void>;
  /**
   * Gives the team a copy of `name`, over any it has there, with what its apps kept in it. Users
   * find it in their list unless they have their own of that name. The desk needs a storage service
   * with team layouts, and the user one of the roles in the desk's `auth.roles.admins`.
   */
  publish(name: string, options?: PublishOptions): Promise<void>;
  /** Takes the team's workspace `name` back: the one for everyone, or for one role. */
  unpublish(name: string, options?: PublishOptions): Promise<void>;
}

export function createWorkspaces(connection: Connection): Workspaces {
  return {
    save: (name) => connection.invoke('save_workspace', { name }),
    restore: (name) => connection.invoke('restore_workspace', { name }),
    list: () => connection.invoke('list_workspaces'),
    delete: (name) => connection.invoke('delete_workspace', { name }),
    setDefault: (name) => connection.invoke('set_default_workspace', { name }),
    publish: (name, options) => connection.invoke('publish_workspace', { ...options, name }),
    unpublish: (name, options) => connection.invoke('unpublish_workspace', { ...options, name }),
  };
}
