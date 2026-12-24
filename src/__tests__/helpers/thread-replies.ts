import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import ThreadReplies from "../../components/review/ThreadReplies.svelte";
import type { Reply } from "../../lib/command-replies.js";
import { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import { clockContext } from "./clock-context.js";
import { aMarkup } from "./markup.js";
import { nothingDrawn } from "./nothing-drawn.js";
import { aReplyId } from "./review-ids.js";
import { aReply } from "./thread-fixture.js";

type ThreadRepliesProps = ComponentProps<typeof ThreadReplies>;

/** Draws the replies of a thread, over no replies and nothing else that
 *  happened to it, save what a test names. */
export function showReplies(overrides: Partial<ThreadRepliesProps> = {}) {
	return render(ThreadReplies, {
		props: {
			replies: [],
			history: [],
			follows: [],
			onreplyedit: async () => true,
			onreplydelete: () => {},
			dismissed: false,
			searchQuery: "",
			editorSession: new ThreadEditorSession(),
			virtualized: false,
			visibility: undefined,
			composer: nothingDrawn,
			...overrides,
		},
		context: clockContext(),
	});
}

/** Replies that read `reply 1`, `reply 2` and on, each a second after the one
 *  before it, from second 1. */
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

/** What happened to the thread, one line of text for each entry drawn. */
export function shownEntries(container: Element): (string | undefined)[] {
	return Array.from(container.querySelectorAll(".thread-replies > li")).map(
		(entry) => entry.textContent?.replace(/\s+/g, " ").trim(),
	);
}
