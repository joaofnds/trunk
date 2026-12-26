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
export const LINE_NUMBER = "[data-range-column]";
/** The code of a line, without its numbers and markers. */
export const LINE_CODE = "[data-code-line]";

/** A word a replacement changed. */
export const CHANGED_WORD = "[data-changed-word]";
/** A space or tab drawn as a glyph. */
export const INVISIBLE = "[data-invisible]";
/** One that ends its line. */
export const TRAILING_SPACE = '[data-invisible="trailing"]';
/** What a jump landed on, while it flashes. */
export const LIT = "[data-lit]";
/** The row that holds a line's threads. */
export const COMMENT_ROW = '[data-testid="comment-row"]';
/** The row that says a file is binary. */
export const BINARY_ROW = '[data-testid="binary-row"]';

/** A pair of lines side by side in the split layout. */
export const SPLIT_ROW = '[data-testid="split-row"]';
/** One half of a pair, blank where its side has no line. */
export const SPLIT_HALF = "[data-side]";

export const RENDERED_DIFF = '[data-testid="rendered-diff"]';
export const RENDERED_BLOCK = '[data-testid="rendered-block"]';
/** Each run of side-by-side columns in a rendered diff. */
export const RENDERED_COLUMNS = '[data-testid="rendered-columns"]';
export const RENDERED_COLUMN = '[data-testid="rendered-column"]';
/** The name beside a line that says who last changed it. */
export const ROW_CREDIT = '[data-testid="row-credit"]';
