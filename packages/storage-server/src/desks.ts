import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import type { Roles } from '@qordia/protocol';
import { isRoles } from '@qordia/protocol/storage';

import { isRole } from './rules';

/** The roles that a desk's manifest grants (`auth.roles`). */
export interface DeskRoles {
  /** The claim of the access token that grants them, such as `groups`. */
  readonly claim: string;
  /** The values of the claim that grant each role, by its name. */
  readonly grants: ReadonlyMap<string, readonly string[]>;
  /** The roles whose users may write the team's documents. */
  readonly admins: readonly string[];
}

/** Who a user is on one desk. */
export interface Member {
  /** The user's roles, in alphabetical order. */
  readonly roles: readonly string[];
  /**
   * If one of those lets them write the team's documents, every role of the desk, whose documents
   * they may then write too.
   */
  readonly manages: readonly string[] | null;
}

const isObject = (it: unknown): it is Record<string, unknown> =>
  typeof it === 'object' && it !== null && !Array.isArray(it);

/** What `it` has, if it is an object. */
const membersOf = (it: unknown) => (isObject(it) ? it : {});

/**
 * The roles of each desk, by its `platform.id`, from `folder`, which has a folder for each desk with
 * the `qordia.json` that the desk opens. Throws if one is no such manifest, if two are of one desk,
 * or if the users of one sign in elsewhere than at `issuer`.
 */
export function loadDesks(folder: string, issuer: string): ReadonlyMap<string, DeskRoles> {
  const desks = new Map<string, DeskRoles>();
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    // Kubernetes keeps what it mounts in folders that start with a dot, and links to them.
    if (entry.name.startsWith('.') || entry.isFile()) continue;
    const file = join(folder, entry.name, 'qordia.json');
    try {
      // With or without a byte order mark, as the desk reads it.
      const text = readFileSync(file, 'utf8').replace(/^\uFEFF/, '');
      const [id, roles] = deskOf(JSON.parse(text), issuer);
      if (desks.has(id)) throw new Error(`another manifest is of the desk \`${id}\` too`);
      desks.set(id, roles);
    } catch (error) {
      throw new Error(`${file}: ${error instanceof Error ? error.message : String(error)}`, {
        cause: error,
      });
    }
  }
  return desks;
}

/** The id and the roles of the desk of `manifest`. The desk checks the rest of it. */
function deskOf(manifest: unknown, issuer: string): [string, DeskRoles] {
  const { platform, auth } = membersOf(manifest);
  const { id } = membersOf(platform);
  const { issuer: theirs, roles } = membersOf(auth);
  if (typeof id !== 'string') throw new Error('it has no `platform.id`');
  if (theirs !== issuer) throw new Error(`its users do not sign in at ${issuer}`);
  const granted = roles ?? { grants: {} };
  if (!isRoles(granted)) throw new Error('its `auth.roles` is malformed');
  return [id, rolesOf(granted)];
}

/** The roles in `auth.roles` of a manifest. */
function rolesOf({ claim = 'groups', grants, admins = [] }: Roles): DeskRoles {
  const roles = new Map(Object.entries(grants));
  const misnamed = [...roles.keys()].find((role) => !isRole(role));
  if (misnamed !== undefined) {
    throw new Error(`its \`auth.roles.grants\` has \`${misnamed}\`, which is no role's name`);
  }
  const unknown = admins.find((role) => !roles.has(role));
  if (unknown !== undefined) {
    throw new Error(`its \`auth.roles.admins\` has \`${unknown}\`, which is not one of its roles`);
  }
  return { claim, grants: roles, admins };
}

/**
 * Who the user with the access token `claims` is on a desk with the roles `desk`. On a desk that the
 * service does not know, and with a token that does not have its claim, they have no role.
 */
export function memberOf(
  desk: DeskRoles | undefined,
  claims: Readonly<Record<string, unknown>>,
): Member {
  if (desk === undefined) return { roles: [], manages: null };
  const claim = claims[desk.claim];
  const values: readonly unknown[] = Array.isArray(claim) ? claim : [claim];
  const has = ([, granting]: [string, readonly string[]]) =>
    granting.some((value) => values.includes(value));
  const roles = [...desk.grants].filter(has).map(([role]) => role);
  const admin = roles.some((role) => desk.admins.includes(role));
  return { roles: roles.sort(), manages: admin ? [...desk.grants.keys()] : null };
}
