declare module '@localSearchIndex' {
  /** By locale, the JSON of the index that MiniSearch loads. */
  const index: Record<string, () => Promise<{ default: string }>>;
  export default index;
}

/** For tools that cannot read a .vue file. Those that can, such as `vue-tsc`, use the file. */
declare module '*.vue' {
  import type { Component } from 'vue';

  const component: Component;
  export default component;
}
