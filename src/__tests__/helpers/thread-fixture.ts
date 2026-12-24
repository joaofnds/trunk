import type { Reply, StateChange, Thread } from "../../lib/command-replies.js";
import { aMarkup } from "./markup.js";
import { FIXTURE_REVIEW_ID } from "./review-fixture.js";
import { aReplyId, aThreadId } from "./review-ids.js";

/**
 * A Thread with the fields every stored thread carries filled in, so a test
 * states only what it is about. A test exercising a non-default state,
 * channel, or reply list passes it explicitly.
 */
export function aThread(overrides: Partial<Thread> = {}): Thread {
	return {
		id: aThreadId("thread-1"),
		review_id: FIXTURE_REVIEW_ID,
		text: "",
		text_html: aMarkup(overrides.text ?? ""),
		anchor: null,
		cached_excerpt: null,
		excerpt_spans: [],
		commit_oid: null,
		content_pin: null,
		resolved_start_line: null,
		state: "open",
		stale: false,
		channel: "human",
		pending: false,
		whole_file: false,
		batch_held: false,
		// What the wire sends for the default "open" state; a test overriding
		// `state` overrides this alongside it, as the backend would.
		allowed_transitions: ["done", "dismissed"],
		replies: [],
		history: [],
		follows: [],
		created_at: 0,
		...overrides,
	};
}

export function aLineThread(props: {
	commitOid: string;
	filePath: string;
	line: number;
}): Thread {
	return aThread({
		id: aThreadId(`${props.commitOid}:${props.filePath}:${props.line}`),
		text: `check ${props.filePath}`,
		anchor: {
			commit_oid: props.commitOid,
			file_path: props.filePath,
			source: "Diff",
			side: "New",
			start_line: props.line,
			end_line: props.line,
		},
	});
}

/**
 * A Thread pinned to a file's own content. `resolvedStartLine` is where the
 * backend last found the block and is the value the inline row renders at, so
 * every test states it; null is a block the file has lost, and also a row
 * written before Trunk stored the column, which is why it does not imply stale.
 */
export function aPinnedThread(props: {
	id: string;
	filePath: string;
	startLine: number;
	endLine: number;
	resolvedStartLine: number | null;
}): Thread {
	return aThread({
		id: aThreadId(props.id),
		text: `pinned ${props.id}`,
		content_pin: {
			file_path: props.filePath,
			block: "pinned block",
			ordinal: 0,
			start_line: props.startLine,
			end_line: props.endLine,
		},
		resolved_start_line: props.resolvedStartLine,
	});
}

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
