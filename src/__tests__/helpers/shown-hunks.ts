import { fireEvent, render } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import HunkView from "../../components/diff/HunkView.svelte";
import SplitView from "../../components/diff/SplitView.svelte";
import type { HunkLayoutProps } from "../../lib/diff/hunk-layout.js";
import { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import type { ContentMode } from "../../lib/types.js";
import {
	added,
	changedFile,
	hunkWith,
	PATH,
	removed,
	unchanged,
} from "./changed-file.js";
import { clockContext } from "./clock-context.js";
import { viewportOf } from "./diff-lines.js";
import { preferencesWith } from "./diff-preferences.js";
import { FakeHunkCommands } from "./fake-hunk-commands.js";
import { FakeSelectedLines } from "./fake-selected-lines.js";
import { restoreLayout, stubLayout } from "./layout-stub.js";
import { plainLayout } from "./plain-layout.js";
import { commentingLeaf } from "./review-props.js";

/** An unchanged line, two removed and one added. Side by side the second
 *  removal faces an empty half. */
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
		...commentingLeaf,
		...plainLayout,
		folds: new ThreadFolds(),
		fileDiffs: [rewritten],
		selectedPath: PATH,
		diffKind: "unstaged",
		hunkCommands: new FakeHunkCommands(),
		preferences: preferencesWith({}),
		selection: new FakeSelectedLines(),
		isMerge: false,
		collapsedFiles: new Set(),
		onfilecollapsetoggle: () => {},
		selectionActions: null,
		repoPath: "/repo",
		...overrides,
	};
}

/** The unstaged change `rewritten`, save what a test names, in one column in a
 *  pane 900 by 400. */
export function showInline(overrides: Partial<HunkLayoutProps> = {}) {
	givePaneABox();
	return render(HunkView, {
		props: hunkLayoutProps(overrides),
		context: clockContext(),
	});
}

/** The same change with its two sides beside each other. */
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

/** Both layouts, for what a reader finds in either. */
export const HUNK_LAYOUTS = [
	{ layout: "inline", show: showInline },
	{ layout: "side by side", show: showSideBySide },
];

function givePaneABox() {
	stubLayout({ width: 900, height: 400 });
	onTestFinished(restoreLayout);
}

export async function scrollRowsTo(top: number): Promise<void> {
	await fireEvent.scroll(viewportOf(document.body), {
		target: { scrollTop: top },
	});
}

/** The given lines of the shown file's hunk selected, with the selection's
 *  actions on the last of them. */
export function selecting(
	lines: readonly number[],
	actions: Partial<NonNullable<HunkLayoutProps["selectionActions"]>> = {},
): Pick<HunkLayoutProps, "selection" | "selectionActions"> {
	return {
		selection: new FakeSelectedLines({ lines }),
		selectionActions: {
			path: PATH,
			hunkIndex: 0,
			lineIndex: Math.max(...lines),
			commentCount: lines.length,
			history: null,
			held: false,
			...actions,
		},
	};
}
