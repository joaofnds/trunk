import type { TestContext } from "vitest";

/** The test a capture is taken for: the signal vitest aborts when it abandons
 *  the test, and the note that then reaches the test's failure. */
export type CaptureTest = Pick<TestContext, "signal" | "annotate">;

/** The warm-up is no test, so nothing abandons its captures, and each of their
 *  waits ends at Playwright's own timeout. */
export const NEVER_ABANDONED = new AbortController().signal;
