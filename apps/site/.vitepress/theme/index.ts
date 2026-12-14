import type { Theme } from 'vitepress';

import Layout from './Layout.vue';
import './style.css';
import './prose.css';

const REFERENCE = '/reference/';

export default {
  Layout,
  enhanceApp({ router }) {
    // The SDK reference is not one of VitePress's pages, so the browser opens it. One that is
    // missing gets the site's error page, which must not ask for it again.
    router.onBeforeRouteChange = (to) => {
      if (!to.startsWith(REFERENCE) || location.pathname.startsWith(REFERENCE)) return true;
      location.assign(to);
      return false;
    };
  },
} satisfies Theme;
