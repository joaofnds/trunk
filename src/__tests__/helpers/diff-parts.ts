/** Selectors for the parts of a diff a test reads, by attributes that stay as
 *  the look changes. */
export const DIFF_VIEWPORT = '[data-testid="diff-viewport"]';
export const DIFF_CONTENT = '[data-testid="diff-content"]';
export const DIFF_SURFACE = '[data-testid="diff-surface"]';
export const DIFF_ROWS = '[data-testid="diff-rows"]';
export const HUNK_HEADER = '[data-testid="hunk-header"]';

export const DIFF_LINE = "[data-diff-line]";
export const ADDED_LINE = '[data-diff-line="Add"]';
export const DELETED_LINE = '[data-diff-line="Delete"]';
export const CONTEXT_LINE = '[data-diff-line="Context"]';
export const LINE_NUMBER = "[data-range-column]";
/** The code of a line, without its numbers and markers. */
export const LINE_CODE = "[data-code-line]";

export const CHANGED_WORD = "[data-changed-word]";
export const INVISIBLE = "[data-invisible]";
export const TRAILING_SPACE = '[data-invisible="trailing"]';
/** What the note at a line's end says of its line break. */
export const ENDING_NOTE = "[data-ending-note]";
export const LIT = "[data-lit]";
export const COMMENT_ROW = '[data-testid="comment-row"]';
/** What stands in for the lines of a file whose diff has none. */
export const FILE_NOTICE = '[data-testid="file-notice"]';

export const SPLIT_ROW = '[data-testid="split-row"]';
/** One half of a pair, blank where its side has no line. */
export const SPLIT_HALF = "[data-side]";

export const RENDERED_DIFF = '[data-testid="rendered-diff"]';
export const RENDERED_BLOCK = '[data-testid="rendered-block"]';
export const RENDERED_COLUMNS = '[data-testid="rendered-columns"]';
export const RENDERED_COLUMN = '[data-testid="rendered-column"]';
export const ROW_CREDIT = '[data-testid="row-credit"]';
