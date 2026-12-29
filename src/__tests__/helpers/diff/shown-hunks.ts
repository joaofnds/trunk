import { fireEvent, render } from "@testing-library/svelte";
import HunkView from "../../../components/diff/HunkView.svelte";
import SplitView from "../../../components/diff/SplitView.svelte";
import { HUNK_HEADER_HEIGHT } from "../../../lib/diff/diff-row-heights.js";
import type {
	DiffHunks,
	HunkLayoutProps,
	SelectionActionsPlace,
} from "../../../lib/diff/hunk-layout.js";
import type { ContentMode } from "../../../lib/files/diff-modes.js";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../changed-file.js";
import { clockContext } from "../clock-context.js";
import { stubLayout } from "../layout-stub.js";
import { ALL_OPEN } from "./comment-offers.js";
import { hunksWith } from "./diff-hunks.js";
import { viewportOf } from "./diff-lines.js";
import { preferencesWith } from "./diff-preferences.js";
import { threadsWith } from "./diff-threads.js";
import { FakeSelectedLines } from "./fake-selected-lines.js";
import { plainLayout } from "./plain-layout.js";

export const rewritten = changedFile([
	hunkWith("@@ -10,3 +10,2 @@", [
		unchanged("context before", 10),
		removed("removed one", 11),
		removed("removed two", 12),
		added("added one", 11),
	]),
]);

function hunkLayoutProps(overrides: Partial<HunkLayoutProps>): HunkLayoutProps {
	return {
		commentOffer: ALL_OPEN.hunk,
		...plainLayout,
		threads: threadsWith({}),
		file: rewritten,
		diffKind: "unstaged",
		hunks: hunksWith({}),
		preferences: preferencesWith({}),
		repoPath: "/repo",
		...overrides,
	};
}

export function showInline(overrides: Partial<HunkLayoutProps> = {}) {
	givePaneABox();
	return render(HunkView, {
		props: hunkLayoutProps(overrides),
		context: clockContext(),
	});
}

export function showSideBySide({
	contentMode = "hunk",
	...overrides
}: Partial<HunkLayoutProps & { contentMode: ContentMode }> = {}) {
	givePaneABox();
	return render(SplitView, {
		props: { ...hunkLayoutProps(overrides), contentMode },
		context: clockContext(),
	});
}

export const HUNK_LAYOUTS = [
	{ layout: "inline", show: showInline },
	{ layout: "side by side", show: showSideBySide },
];

function givePaneABox() {
	stubLayout({ width: 900, height: 400 });
}

export async function scrollRowsTo(top: number): Promise<void> {
	await fireEvent.scroll(viewportOf(document.body), {
		target: { scrollTop: top },
	});
}

export function selecting(
	lines: readonly number[],
	{
		commentLineCount = lines.length,
		...actions
	}: Partial<SelectionActionsPlace & Pick<DiffHunks, "commentLineCount">> = {},
): DiffHunks {
	return hunksWith({
		selection: new FakeSelectedLines({ lines }),
		commentLineCount,
		selectionActions: {
			hunkIndex: 0,
			lineIndex: Math.max(...lines),
			history: null,
			held: false,
			...actions,
		},
	});
}

export function topOfLine(line: number): number {
	return HUNK_HEADER_HEIGHT + (line - 1) * 18;
}
