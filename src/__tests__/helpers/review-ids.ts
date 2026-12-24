import type { ReplyId, ReviewId, ThreadId } from "../../lib/command-replies.js";

// The window takes these ids from the backend and never makes one, so a test that
// stands in for the backend makes them here.

export function aReviewId(written: string): ReviewId {
	return written as ReviewId;
}

export function aThreadId(written: string): ThreadId {
	return written as ThreadId;
}

export function aReplyId(written: string): ReplyId {
	return written as ReplyId;
}
