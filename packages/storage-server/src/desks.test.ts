import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { type DeskRoles, loadDesks, memberOf } from './desks';

const ISSUER = 'https://login.acme.example';
const ROLES = {
  grants: { trader: ['g-traders'], risk: ['g-risk', 'g-audit'], 'desk-team': ['g-desk-team'] },
  admins: ['desk-team'],
};

let folder = '';
beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'qordia-desks-'));
});
afterEach(() => {
  rmSync(folder, { recursive: true });
});

/** Writes the manifest of the desk `id` in `at`, with `roles` and sign-in at `issuer`. */
function write(at: string, id: unknown, roles?: unknown, issuer = ISSUER) {
  mkdirSync(join(folder, at));
  const manifest = { platform: { id, name: 'Desk' }, auth: { issuer, clientId: 'desk', roles } };
  writeFileSync(join(folder, at, 'qordia.json'), `\uFEFF${JSON.stringify(manifest)}`);
}

describe('loadDesks', () => {
  it('reads the roles of each desk in a folder, and nothing else that is there', () => {
    write('a', 'trading', { ...ROLES, claim: 'roles' });
    write('b', 'research');
    write('..data', 1);
    writeFileSync(join(folder, 'README.md'), '');
    const desks = loadDesks(folder, ISSUER);
    expect([...desks.keys()].sort()).toEqual(['research', 'trading']);
    expect(desks.get('trading')).toEqual({
      claim: 'roles',
      grants: new Map(Object.entries(ROLES.grants)),
      admins: ['desk-team'],
    });
    expect(desks.get('research')).toEqual({ claim: 'groups', grants: new Map(), admins: [] });
  });

  it('refuses a folder with a desk that it cannot use', () => {
    const refused = (why: string, prepare: () => void) => {
      prepare();
      expect(() => loadDesks(folder, ISSUER)).toThrow(why);
      rmSync(folder, { recursive: true });
      mkdirSync(folder);
    };
    const desk = (roles: unknown) => () => {
      write('a', 'a', roles);
    };
    refused('its users do not sign in at', () => {
      write('a', 'a', ROLES, 'https://login.other.example');
    });
    refused('it has no `platform.id`', () => {
      write('a', 1);
    });
    refused('another manifest is of the desk `a` too', () => {
      write('a', 'a');
      write('b', 'a');
    });
    refused('qordia.json', () => {
      mkdirSync(join(folder, 'a'));
    });
    refused('its `auth.roles` is malformed', desk({ grants: ['trader'] }));
    refused('its `auth.roles` is malformed', desk({ grants: { trader: 'g' } }));
    refused('its `auth.roles` is malformed', desk({ grants: {}, admin: ['misspelt'] }));
    refused("`No Role`, which is no role's name", desk({ grants: { 'No Role': [] } }));
    refused("which is no role's name", desk({ grants: { ['r'.repeat(65)]: [] } }));
    refused('`boss`, which is not one of its roles', desk({ ...ROLES, admins: ['boss'] }));
  });
});

describe('memberOf', () => {
  const desk: DeskRoles = {
    claim: 'groups',
    grants: new Map(Object.entries(ROLES.grants)),
    admins: ROLES.admins,
  };
  const rolesOf = (groups: unknown) => memberOf(desk, { groups }).roles;

  it('gives a user each role that a value of the claim grants, in order', () => {
    expect(rolesOf(['g-traders', 'g-audit', 'g-unknown'])).toEqual(['risk', 'trader']);
    expect(rolesOf('g-traders')).toEqual(['trader']);
    expect(memberOf(desk, { groups: ['g-desk-team'] }).manages).toEqual([
      'trader',
      'risk',
      'desk-team',
    ]);
    expect(memberOf(desk, { groups: ['g-traders'] }).manages).toBeNull();
  });

  it('gives none without the claim, or on a desk that the service does not know', () => {
    for (const groups of [undefined, null, 1, [], [undefined], {}]) {
      expect(rolesOf(groups)).toEqual([]);
    }
    const unknown = memberOf(undefined, { groups: ['g-desk-team'] });
    expect(unknown).toEqual({ roles: [], manages: null });
  });
});
