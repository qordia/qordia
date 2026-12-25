import type { DesktopAgent } from '@finos/fdc3-standard';

/**
 * Waits until the page has joined the desktop agent, which it does only once it has loaded: until
 * then the desk knows no agent there. `window.fdc3` waits for that, so its first answer tells. A
 * program without one has joined by the time it connects.
 */
export function joining(): () => Promise<unknown> {
  let joined: Promise<unknown> | undefined;
  const join = async (): Promise<unknown> => {
    const { fdc3 } = globalThis as { fdc3?: DesktopAgent };
    return fdc3?.getInfo().catch(() => undefined);
  };
  return () => (joined ??= join());
}
