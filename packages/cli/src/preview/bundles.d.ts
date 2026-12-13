/** A module's bundle, as `cargo xtask codegen` builds it: the definition it passes to `defineModule`. */
declare module '@qordia/*/dist/index.js' {
  import type { ModuleDefinition } from '@qordia/module';

  const definition: ModuleDefinition;
  export default definition;
}
