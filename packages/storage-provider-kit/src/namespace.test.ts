import { describe, expect, it } from 'vitest';

import { longestNamespace, namespace, userKey } from './namespace';

// crates/qordia-workspace/src/place.rs has the same names, so the Rust and Node servers share one
// database.
describe('namespace', () => {
  it('names places as the Rust stores do', () => {
    const alice = userKey('https://login.example', 'alice');
    expect(alice).toBe('7fed9e998d3d156cc6b26f2dbf3c0ed7f7f1ee0ce74b14fa3e283eaf713c2de0');
    expect(namespace('trading', { user: alice }, 'workspace')).toBe(
      `trading/user.${alice}/workspace`,
    );
    expect(namespace('trading', { user: alice }, 'seen')).toBe(`trading/user.${alice}/seen`);
    expect(namespace('trading', 'team', 'theme')).toBe('trading/team/theme');
    const traders = namespace('trading', { role: 'trader' }, 'theme');
    expect(traders).toBe('trading/team.trader/theme');
    expect(longestNamespace).toBe(336);
  });

  it('tells the users of two providers apart', () => {
    expect(userKey('ab', 'c')).not.toBe(userKey('a', 'bc'));
  });
});
