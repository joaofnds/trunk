/** Selectors for the parts of a review thread's card, by attributes that stay
 *  as the look changes. */
export const THREAD_CARD = "[data-thread-id]";
export const THREAD_STATE = '[data-testid="thread-state"]';
export const THREAD_STALE = '[data-testid="thread-stale"]';
export const THREAD_ORPHANED = '[data-testid="thread-orphaned"]';
/** The file a card in the panel names, with its lines. */
export const THREAD_FILE = '[data-testid="thread-file"]';
/** The lines a card in the diff names. */
export const THREAD_LINES = '[data-testid="thread-lines"]';
/** What a card under its file's heading is about: lines, a file or a commit. */
export const THREAD_SCOPE = '[data-testid="thread-scope"]';

export const THREAD_MESSAGE = '[data-testid="thread-message"]';
export const MESSAGE_ACTIONS = '[data-testid="message-actions"]';
export const PENDING_PILL = '[data-testid="state-pill"][data-state="pending"]';
export const COMMENT_BODY = "[data-thread-root-body]";
export const REPLY_BODY = "[data-thread-reply-body]";
/** A reply, or a change of state between replies. */
export const THREAD_ENTRY = "[data-thread-entry]";

export const EXCERPT = '[data-testid="excerpt"]';
export const EXCERPT_NUMBER = '[data-testid="excerpt-number"]';
/** The code of an excerpt's line, without the break that ends it. */
export const EXCERPT_CODE = '[data-testid="excerpt-code"]';
