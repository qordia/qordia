import type { ErrorCode, PlatformError } from './generated/index';

/** How many errors within one another are searched for the desk's own. */
const MAX_CAUSES = 5;

/** What every Qordia call rejects with: the one public error model, as an `Error`. */
export class QordiaError extends Error implements PlatformError {
  override readonly name = 'QordiaError';
  /** The stable category to act on. */
  readonly code: ErrorCode;
  /** Structured context, such as the JSON path of an invalid field. */
  readonly details: Record<string, unknown>;

  constructor({ code, message, details = {} }: PlatformError) {
    super(message);
    this.code = code;
    this.details = details;
  }

  /**
   * `error` as a `QordiaError`: a `PlatformError`, or the one that caused `error`, as it is, and
   * anything else as `internal`.
   */
  static from(error: unknown): QordiaError {
    let cause = error;
    for (let depth = 0; depth < MAX_CAUSES; depth += 1) {
      if (cause instanceof QordiaError) {
        return cause;
      }
      if (isPlatformError(cause)) {
        return new QordiaError(cause);
      }
      cause = cause instanceof Error ? cause.cause : undefined;
    }
    return new QordiaError({ code: 'internal', message: String(error) });
  }
}

/**
 * Whether `error` is a `PlatformError` from the runtime, or a `QordiaError` from the preload, which has
 * its own copy of the class. Other errors have codes of their own, such as `DOMException`.
 */
function isPlatformError(error: unknown): error is PlatformError {
  return (
    typeof error === 'object' &&
    error !== null &&
    'code' in error &&
    (!(error instanceof Error) || error.name === 'QordiaError')
  );
}
