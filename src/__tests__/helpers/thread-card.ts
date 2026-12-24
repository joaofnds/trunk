import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import ThreadCard from "../../components/review/ThreadCard.svelte";
import type { Anchor, Thread } from "../../lib/command-replies.js";
import { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import { clockContext } from "./clock-context.js";
import { aThreadId } from "./review-ids.js";
import { aThread } from "./thread-fixture.js";

type ThreadCardProps = ComponentProps<typeof ThreadCard>;

/** Lines 10 and 11 of `src/foo.ts` in the diff of `abc123`. */
export const linesTenAndEleven: Anchor = {
	commit_oid: "abc123",
	file_path: "src/foo.ts",
	source: "Diff",
	side: "New",
	start_line: 10,
	end_line: 11,
};

/** The thread `c1`, a comment of the user's on `linesTenAndEleven`. */
export function aLineComment(overrides: Partial<Thread> = {}): Thread {
	return aThread({
		id: aThreadId("c1"),
		text: "needs a null check here",
		anchor: linesTenAndEleven,
		cached_excerpt: "+const x = 2;\n const y = 3;",
		commit_oid: "abc123",
		...overrides,
	});
}

/** The same comment once the user settled it as done. */
export function aDoneComment(overrides: Partial<Thread> = {}): Thread {
	return aLineComment({
		state: "done",
		allowed_transitions: ["open"],
		...overrides,
	});
}

export function threadCardProps(
	thread: Thread,
	overrides: Partial<ThreadCardProps> = {},
): ThreadCardProps {
	return {
		thread,
		repoPath: "/repo",
		onedit: async () => true,
		ondelete: () => {},
		confirmDelete: true,
		variant: "panel",
		editorSessionForThread: undefined,
		...overrides,
	};
}

/** What keeps every thread's unfinished text in `session`. */
export function keptIn(session = new ThreadEditorSession()) {
	return { editorSessionForThread: () => session };
}

/** Draws the card of `thread` in the repository `/repo`. */
export function showThread(
	thread: Thread,
	overrides: Partial<ThreadCardProps> = {},
) {
	return render(ThreadCard, {
		props: threadCardProps(thread, overrides),
		context: clockContext(),
	});
}
