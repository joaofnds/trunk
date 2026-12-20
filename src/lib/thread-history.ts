import type { PressAnswer, PressTarget } from "./file-history-visit.svelte.js";
import { safeInvoke } from "./invoke.js";
import type { Refusal } from "./line-author.js";
import type { ShownFile } from "./shown-file.js";
import type { Anchor, ContentPin, Thread } from "./types.js";

/** Where a review thread was left: the lines its anchor names, or the whole
 *  file where the comment is about the file. */
export interface ThreadPlace {
	readonly anchor: Anchor;
	readonly wholeFile: boolean;
}

/** What pressing for a thread's history reads before it presses: nothing, the
 *  first parent of the commit whose lines it took out, or where the working
 *  tree holds the block a current-file comment is on now. A read shows
 *  `asked`, the lines as the thread names them, while it runs. */
export type ThreadHistory =
	| { readonly read: "nothing"; readonly target: PressTarget }
	| {
			readonly read: "parent";
			readonly asked: PressTarget;
			readonly place: ThreadPlace;
	  }
	| {
			readonly read: "pin";
			readonly asked: PressTarget;
			readonly pin: ContentPin;
	  };

/** The history a thread opens, or null for a comment on no file. A stale
 *  thread's text changed since the comment, so it opens its file's history
 *  where the file is now, in the working tree, as a comment on the current
 *  file does when it is about the whole file. */
export function threadHistory(thread: Thread): ThreadHistory | null {
	const pin = thread.content_pin ?? null;
	if (pin !== null) {
		if (thread.stale || thread.whole_file)
			return { read: "nothing", target: workingTreeFile(pin.file_path) };

		const asked = linesOf(
			{ side: { type: "workingTree" }, path: pin.file_path },
			pin.start_line,
			pin.end_line,
			null,
		);
		return { read: "pin", asked, pin };
	}

	const { anchor } = thread;
	if (anchor === null) return null;
	if (thread.stale)
		return { read: "nothing", target: workingTreeFile(anchor.file_path) };

	const place = { anchor, wholeFile: thread.whole_file };
	const onCommit = onSide(place, anchor.commit_oid);
	if (anchor.side === "Old") return { read: "parent", asked: onCommit, place };

	return { read: "nothing", target: onCommit };
}

/** What a thread's history action is called, or null where it has none. */
export function threadHistoryName(
	thread: Thread,
): "Line history" | "File history" | null {
	if (threadHistory(thread) === null) return null;

	return thread.whole_file || thread.stale ? "File history" : "Line history";
}

/** The lines a commit took out, or its file, where `parent`, the commit's first
 *  parent, holds them, at the path the anchor names, as the review reads the
 *  anchor. */
export function foundBefore(
	place: ThreadPlace,
	parent: string | null,
): PressTarget | PressAnswer {
	if (parent === null)
		return {
			status: "failed",
			message: "No commit before this one holds these lines.",
		};

	return onSide(place, parent);
}

/** Where a current-file comment's block sits in the working tree now, as one
 *  read found it, with that read's version id, or why it sits nowhere. */
export type PinnedLines =
	| {
			readonly status: "found";
			readonly first: number;
			readonly last: number;
			readonly shownId: string;
	  }
	| { readonly status: "gone" }
	| { readonly status: "unnumbered" }
	| { readonly status: "refused"; readonly reason: Refusal };

type WirePinnedLines =
	| { status: "found"; first: number; last: number; shown_id: string }
	| { status: "gone" }
	| { status: "unnumbered" }
	| { status: "refused"; reason: Refusal };

/** Finds where `pin`'s block sits in the working tree of the repository at
 *  `repoPath` now. */
export async function readPinnedLines(
	repoPath: string,
	pin: ContentPin,
): Promise<PinnedLines> {
	const located = await safeInvoke<WirePinnedLines>("pinned_lines", {
		path: repoPath,
		filePath: pin.file_path,
		block: pin.block,
		ordinal: pin.ordinal,
	});
	if (located.status !== "found") return located;

	const { first, last, shown_id: shownId } = located;
	return { status: "found", first, last, shownId };
}

const PIN_ANSWERS = {
	gone: "The text changed since the comment, so the file no longer holds its lines.",
	unnumbered:
		"Git numbers this file's lines differently from the file on disk, as where a line breaks at a lone carriage return, so the comment's lines cannot be followed.",
};

/** The lines a current-file comment is on, on the version the read found
 *  them in, or why the read found none to follow. */
export function foundPinned(
	pin: ContentPin,
	located: PinnedLines,
): PressTarget | PressAnswer {
	switch (located.status) {
		case "found":
			return linesOf(
				{ side: { type: "workingTree" }, path: pin.file_path },
				located.first,
				located.last,
				located.shownId,
			);
		case "refused":
			return located;
		default:
			return { status: "failed", message: PIN_ANSWERS[located.status] };
	}
}

function onSide(place: ThreadPlace, oid: string): PressTarget {
	const shown: ShownFile = {
		side: { type: "commit", oid },
		path: place.anchor.file_path,
	};
	if (place.wholeFile) return { kind: "file", shown };

	const { start_line: first, end_line: last } = place.anchor;
	return linesOf(shown, first, last, null);
}

function workingTreeFile(path: string): PressTarget {
	return { kind: "file", shown: { side: { type: "workingTree" }, path } };
}

function linesOf(
	shown: ShownFile,
	first: number,
	last: number,
	shownId: string | null,
): PressTarget {
	return {
		kind: "lines",
		shown: {
			...shown,
			lines: { first, last },
			shownId,
			ignoreWhitespace: false,
		},
	};
}
