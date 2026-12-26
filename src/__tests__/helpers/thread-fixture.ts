import type { Reply, StateChange } from "../../lib/command-replies.js";
import { aMarkup } from "./markup.js";
import { aReplyId } from "./review-ids.js";

export function aReply(overrides: Partial<Reply> = {}): Reply {
	return {
		id: aReplyId("reply-1"),
		text: "",
		text_html: aMarkup(""),
		channel: "human",
		created_at: 1_000,
		pending: false,
		seen: true,
		...overrides,
	};
}

export function aStateChange(
	overrides: Partial<StateChange> = {},
): StateChange {
	return {
		state: "addressed",
		channel: "agent",
		commit: null,
		created_at: 1_000,
		...overrides,
	};
}
