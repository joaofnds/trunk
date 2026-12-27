import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import InlineThread from "../../../components/review/InlineThread.svelte";
import PanelThread from "../../../components/review/PanelThread.svelte";
import type { Anchor, Thread } from "../../../lib/command-replies.js";
import { ThreadEditorSession } from "../../../lib/review/review-editors.svelte.js";
import { ThreadFolds } from "../../../lib/review/thread-folds.svelte.js";
import { clockContext } from "../clock-context.js";
import { aThreadId } from "../review-ids.js";
import { ThreadBuilder } from "../thread-builder.js";
import { COMMENT_BODY } from "../thread-parts.js";
import { shownAtOnce } from "./shown-at-once.js";

type PanelThreadProps = ComponentProps<typeof PanelThread>;

export const linesTenAndEleven: Anchor = {
	commit_oid: "abc123",
	file_path: "src/foo.ts",
	source: "Diff",
	side: "New",
	start_line: 10,
	end_line: 11,
};

export const lineComment = new ThreadBuilder({
	id: aThreadId("c1"),
	text: "needs a null check here",
	cached_excerpt: "+const x = 2;\n const y = 3;",
	commit_oid: "abc123",
}).onLines(linesTenAndEleven);

export const pinnedComment = new ThreadBuilder({
	id: aThreadId("c2"),
	cached_excerpt: "const answer = 42;",
})
	.pinnedTo({
		file_path: "src/untouched.ts",
		block: "const answer = 42;",
		start_line: 1,
	})
	.build();

export const wholeFileComment = lineComment
	.with({ whole_file: true, cached_excerpt: null })
	.onLines({
		...linesTenAndEleven,
		source: "FullFile",
		start_line: 1,
		end_line: 609,
	})
	.build();

export function panelThreadProps(
	thread: Thread,
	overrides: Partial<PanelThreadProps> = {},
): PanelThreadProps {
	return {
		thread,
		repoPath: "/repo",
		editor: new ThreadEditorSession(shownAtOnce),
		folds: new ThreadFolds(),
		searchQuery: "",
		unread: false,
		orphanReason: null,
		focused: false,
		cursorShown: false,
		onfocusrequest: () => {},
		onjump: () => {},
		...overrides,
	};
}

/** The card as the review panel draws it. */
export function showThread(
	thread: Thread,
	overrides: Partial<PanelThreadProps> = {},
	context = clockContext(),
) {
	return render(PanelThread, {
		props: panelThreadProps(thread, overrides),
		context,
	});
}

/** The card as the diff and a commit's notes draw it. */
export function showInlineThread(
	thread: Thread,
	overrides: Partial<ComponentProps<typeof InlineThread>> = {},
) {
	return render(InlineThread, {
		props: {
			thread,
			repoPath: "/repo",
			editor: new ThreadEditorSession(shownAtOnce),
			folds: new ThreadFolds(),
			virtualized: false,
			split: false,
			...overrides,
		},
		context: clockContext(),
	});
}

export function commentBody(container: Element) {
	return container.querySelector(COMMENT_BODY);
}

export const inAList = () => ({
	editor: new ThreadEditorSession(shownAtOnce),
	virtualized: true,
});
