import type { TestContext } from "vitest";

export type CaptureTest = Pick<TestContext, "signal" | "annotate">;

export const NEVER_ABANDONED = new AbortController().signal;
