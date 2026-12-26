import type {
	Reply,
	StateChange,
	ThreadFollow,
} from "../../lib/command-replies.js";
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

export function aFollow(overrides: Partial<ThreadFollow> = {}): ThreadFollow {
	return {
		from: "d6348df0b8d4f6a9c1e2b3d4f5a6b7c8d9e0f1a2",
		to: "1c0540b0b8d4f6a9c1e2b3d4f5a6b7c8d9e0f1a2",
		created_at: 1_000,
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
