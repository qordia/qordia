/**
 * Checks that a storage service speaks the Qordia Storage Protocol v1 (`schemas/state-api.yaml`),
 * over HTTP, as two of its users: documents, conditions, isolation, limits, streams of changes and
 * the team's documents by role. A service in any language can run it with `npx @qordia/storage-conformance`.
 *
 * @packageDocumentation
 */
import { DOCUMENTS } from './documents';
import { EVENTS } from './events';
import { LIMITS } from './limits';
import { type Result, type ServiceUnderTest, run } from './service';
import { TEAM } from './team';

export { type TestIssuer, testIssuer } from './issuer';
export type { Result, ServiceUnderTest, TeamUnderTest } from './service';

/** Runs every check on `service`, and removes what they wrote. */
export function checkService(service: ServiceUnderTest): Promise<Result[]> {
  return run(service, [
    { checks: { ...DOCUMENTS, ...LIMITS } },
    { checks: EVENTS, needs: 'live' },
    { checks: TEAM, needs: 'teamRoles' },
  ]);
}
