// The three ways a call fails besides a malformed call (TypeError) and
// an aborted one (the signal's reason).

/** The program refused: its errors object, with the first error's facts as properties. */
export class EngineError extends Error {
  /** @param {string | undefined} format @param {Array<Record<string, any>>} errors */
  constructor(format, errors) {
    const first = errors[0];
    super(errors.map((e) => `${e.code}${e.path ? ` at ${e.path}` : ""}: ${e.message}${e.hint ? ` (${e.hint})` : ""}`).join("; "));
    this.name = "EngineError";
    this.format = format;
    this.errors = errors;
    this.code = first.code;
    this.path = first.path;
    this.hint = first.hint;
    this.detail = first.detail;
    this.matches = first.matches;
    this.span = first.span;
  }
}

/** A failure outside the program's contract: it cannot run, broke, or printed more than the limit. */
export class EngineFailure extends Error {
  /** @param {string} message @param {ErrorOptions} [options] */
  constructor(message, options) {
    super(message, options);
    this.name = "EngineFailure";
  }
}

/** The call ran past the engine's time limit. */
export class EngineTimeout extends EngineFailure {
  /** @param {number} timeout */
  constructor(timeout) {
    super(`the call ran past its time limit of ${timeout} ms`);
    this.name = "EngineTimeout";
  }
}
