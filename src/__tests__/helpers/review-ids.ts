import type { ReplyId, ReviewId, ThreadId } from "../../lib/command-replies.js";

export function aReviewId(written: string): ReviewId {
	return written as ReviewId;
}

export function aThreadId(written: string): ThreadId {
	return written as ThreadId;
}

export function aReplyId(written: string): ReplyId {
	return written as ReplyId;
}
