/**
 * The qordia CLI's library: what a release of the runtime publishes, which its pipeline writes. The
 * commands themselves are the `qordia` program, and `@qordia/cli/program` runs them.
 *
 * @packageDocumentation
 */
export { runtimePlatform, type RuntimePlatform } from './runtime/platform';
export { runtimeLimits } from './engine';
export {
  RUNTIME_FOLDER,
  SIGNATURE,
  STATEMENT,
  runtimeStatement,
  signRuntime,
  statementName,
  type BuiltRuntime,
} from './runtime/release';
export { resolveRuntime } from './runtime/resolve';
export { keySigner, pemSigner, publicJwk, type Signer } from './sign';
