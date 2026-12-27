import { render } from "@testing-library/svelte";
import ThreadReplies from "../../../components/review/ThreadReplies.svelte";
import type { Reply, Thread } from "../../../lib/command-replies.js";
import { ThreadEditorSession } from "../../../lib/review/review-editors.svelte.js";
import { clockContext } from "../clock-context.js";
import { aMarkup } from "../markup.js";
import { aReplyId } from "../review-ids.js";
import { textOf } from "../shown-text.js";
import { ThreadBuilder } from "../thread-builder.js";
import { aReply } from "../thread-fixture.js";
import { THREAD_ENTRY } from "../thread-parts.js";
import { shownAtOnce } from "./shown-at-once.js";

export function showReplies(
	thread: Partial<Thread>,
	editor = new ThreadEditorSession(shownAtOnce),
) {
	return render(ThreadReplies, {
		props: {
			thread: new ThreadBuilder(thread).build(),
			repoPath: "/repo",
			editor,
			searchQuery: "",
			virtualized: false,
			ondelete: () => {},
		},
		context: clockContext(),
	});
}

export function repliesInOrder(count: number): Reply[] {
	return Array.from({ length: count }, (_, index) => {
		const text = `reply ${index + 1}`;
		return aReply({
			id: aReplyId(`r${index + 1}`),
			text,
			text_html: aMarkup(text),
			created_at: index + 1,
		});
	});
}

export function threadWithReplies(count: number): Thread {
	return new ThreadBuilder({ replies: repliesInOrder(count) }).build();
}

export function shownEntries(container: Element): string[] {
	return Array.from(container.querySelectorAll(THREAD_ENTRY)).map(textOf);
}
