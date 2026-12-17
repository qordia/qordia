/**
 * The qordia CLI's library: what a release of the runtime publishes, which its pipeline writes. The
 * commands themselves are the `qordia` program.
 *
 * @packageDocumentation
 */
export { runtimePlatform, type RuntimePlatform } from './runtime/platform';
export { runtimeStatement, signRuntime, statementName, type BuiltRuntime } from './runtime/release';
export { publicJwk } from './sign';
