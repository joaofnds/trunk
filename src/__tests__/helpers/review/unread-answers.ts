import type { Reply, Thread } from "../../../lib/command-replies.js";
import { aMarkup } from "../markup.js";
import { aReplyId, aThreadId } from "../review-ids.js";
import { COMMIT_A } from "../review-panel-host.js";
import { ThreadBuilder } from "../thread-builder.js";
import { aReply } from "../thread-fixture.js";

export function anUnseenAnswer(id: string, text: string): Reply {
	return aReply({
		id: aReplyId(id),
		channel: "agent",
		text_html: aMarkup(`<p>${text}</p>`),
		created_at: 2_000,
		seen: false,
	});
}

function question(id: string): ThreadBuilder {
	return new ThreadBuilder({
		id: aThreadId(id),
		text: `question ${id}`,
		replies: [anUnseenAnswer(`${id}-answer`, `answer on ${id}`)],
	});
}

export function answered(id: string): Thread {
	return question(id).with({ commit_oid: COMMIT_A }).build();
}

export function answeredOnFile(id: string): Thread {
	return question(id)
		.onLines({
			commit_oid: COMMIT_A,
			file_path: "src/main.ts",
			start_line: 10,
			end_line: 12,
		})
		.build();
}

export function seen(thread: Thread): Thread {
	return {
		...thread,
		replies: thread.replies.map((reply) => ({ ...reply, seen: true })),
	};
}
