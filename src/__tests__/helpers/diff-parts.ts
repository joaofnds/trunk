/** Selectors for the parts of a diff a test reads, by attributes that stay as
 *  the look changes. */
export const DIFF_VIEWPORT = '[data-testid="diff-viewport"]';
export const DIFF_CONTENT = '[data-testid="diff-content"]';
/** The window that holds still while the content scrolls behind it. */
export const DIFF_SURFACE = '[data-testid="diff-surface"]';
/** The box the drawn rows sit in, moved as the reader scrolls and pans. */
export const DIFF_ROWS = '[data-testid="diff-rows"]';
export const HUNK_HEADER = '[data-testid="hunk-header"]';

export const DIFF_LINE = "[data-diff-line]";
export const ADDED_LINE = '[data-diff-line="Add"]';
export const DELETED_LINE = '[data-diff-line="Delete"]';
export const CONTEXT_LINE = '[data-diff-line="Context"]';
/** The code of a line, without its numbers and markers. */
export const LINE_CODE = "[data-code-line]";

/** A pair of lines side by side in the split layout. */
export const SPLIT_ROW = '[data-testid="split-row"]';
/** One half of a pair, blank where its side has no line. */
export const SPLIT_HALF = "[data-side]";

export const RENDERED_DIFF = '[data-testid="rendered-diff"]';
export const RENDERED_BLOCK = '[data-testid="rendered-block"]';
