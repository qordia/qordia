// A program in `pnpm test:bridge` and `pnpm test:native` that gives the desk a secret that is no good, in
// the environment where the runtime puts the secret of a program it starts.
import { connect } from '@qordia/node';

try {
  await connect({ timeout: 5_000 });
  console.log('joined');
} catch (error) {
  const { name, code } = /** @type {{ name?: unknown, code?: unknown }} */ (error);
  console.log(`refused: ${String(name)} ${String(code)}`);
}
