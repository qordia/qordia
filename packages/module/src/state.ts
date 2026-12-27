import type { Listener } from '@finos/fdc3-standard';
import type { SetOptions } from '@qordia/platform';

/**
 * What the module keeps on the desk for the signed-in user: any JSON, by key. No app and no other
 * module reaches it. What the user picks for the module is better a setting, which the desk can
 * give a value too.
 */
export interface ModuleState {
  /** The value of `key`, or `null` without one. */
  get(key: string): Promise<unknown>;
  /**
   * Gives `key` the value `value`, which follows the user to other computers if the desk has a
   * state service, unless it is `sensitive`.
   */
  set(key: string, value: unknown, options?: Pick<SetOptions, 'sensitive'>): Promise<void>;
  delete(key: string): Promise<void>;
  /**
   * Calls `handler` with the value of `key` now, and each time it changes, here or on another
   * computer. The value is `null` while the key has none.
   */
  subscribe(key: string, handler: (value: unknown) => void): Promise<Listener>;
}
