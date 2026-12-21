// `node tools/release/kms-key.mjs <arn>`: prints the public part of the release key in AWS KMS that
// `<arn>` names, as an entry of `packages/cli/runtime-keys.json`, with the AWS CLI's credentials
// (docs/security/releases.md). Build the CLI first, with `pnpm build`.
import { publicJwk } from '@qordia/cli';

import { kmsPublicKey } from './kms.mjs';

const [arn, ...rest] = process.argv.slice(2);
if (arn === undefined || rest.length > 0) {
  console.error('Usage: node tools/release/kms-key.mjs <arn>');
  process.exit(2);
}
console.log(JSON.stringify(publicJwk(kmsPublicKey(arn))));
