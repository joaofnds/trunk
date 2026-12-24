import type { Reply, Thread } from "../../lib/command-replies.js";
import { aMarkup } from "./markup.js";
import { aReplyId, aThreadId } from "./review-ids.js";
import { COMMIT_A } from "./review-panel-host.js";
import { aReply, aThread } from "./thread-fixture.js";

/** The agent's reply `id`, which reads `text` and nobody has seen. */
export function anUnseenAnswer(id: string, text: string): Reply {
	return aReply({
		id: aReplyId(id),
		channel: "agent",
		text_html: aMarkup(`<p>${text}</p>`),
		created_at: 2_000,
		seen: false,
	});
}

/** A note on a commit that the agent answered, unseen, without moving its state. */
export function answered(id: string): Thread {
	return aThread({
		id: aThreadId(id),
		text: `question ${id}`,
		commit_oid: COMMIT_A,
		replies: [anUnseenAnswer(`${id}-answer`, `answer on ${id}`)],
	});
}

/** `answered`, on a file of the commit. */
export function answeredOnFile(id: string): Thread {
	return {
		...answered(id),
		commit_oid: null,
		anchor: {
			commit_oid: COMMIT_A,
			file_path: "src/main.ts",
			source: "Diff",
			side: "New",
			start_line: 10,
			end_line: 12,
		},
	};
}

/** `thread` once each of its replies is seen. */
export function seen(thread: Thread): Thread {
	return {
		...thread,
		replies: thread.replies.map((reply) => ({ ...reply, seen: true })),
	};
}
