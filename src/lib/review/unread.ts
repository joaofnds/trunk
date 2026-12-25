import type { Reply, Thread } from "../command-replies.js";

export function isUnseenAgentReply(reply: Reply): boolean {
	return reply.channel === "agent" && !reply.seen;
}

export function unseenAgentReplies(thread: Thread): readonly Reply[] {
	return thread.replies.filter(isUnseenAgentReply);
}

export function isUnread(thread: Thread): boolean {
	return unseenAgentReplies(thread).length > 0;
}
