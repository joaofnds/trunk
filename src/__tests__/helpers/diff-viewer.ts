import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { onTestFinished } from "vitest";
import DiffViewer from "../../components/diff/DiffViewer.svelte";
import { sidesOf } from "../../lib/files/diff-sides.js";
import { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import { clockContext } from "./clock-context.js";
import { preferencesWith } from "./diff-preferences.js";
import { FakeHunkCommands } from "./fake-hunk-commands.js";
import { FakeSelectedLines } from "./fake-selected-lines.js";
import { restoreLayout, stubLayout } from "./layout-stub.js";
import { nothingDrawn } from "./nothing-drawn.js";
import { noAuthors } from "./plain-layout.js";
import { repliesShown } from "./replies-shown.js";
import { commentingDiff } from "./review-props.js";

export type DiffViewerProps = ComponentProps<typeof DiffViewer>;

/** An unstaged diff in inline hunks. A test names the files, and only the other
 *  props its behavior turns on. */
function diffViewerProps(
	overrides: Partial<DiffViewerProps> = {},
): DiffViewerProps {
	return {
		...commentingDiff,
		folds: new ThreadFolds(),
		contentMode: "hunk",
		preferences: preferencesWith({}),
		renderMode: "source",
		fileDiffs: [],
		commitDetail: null,
		selectedPath: overrides.fileDiffs?.[0]?.path ?? "README.md",
		diffKind: "unstaged",
		loading: false,
		hunkCommands: new FakeHunkCommands(),
		selection: new FakeSelectedLines(),
		isMerge: false,
		keysActive: true,
		collapsedFiles: new Set(),
		onfilecollapsetoggle: () => {},
		selectionActions: null,
		authors: noAuthors,
		sides: sidesOf({ kind: "unstaged", commit: null }),
		subject: "",
		repoPath: "/repo",
		oncommentfullfile: () => {},
		children: nothingDrawn,
		openAt: null,
		emptyCommit: false,
		payloadStale: false,
		superseded: false,
		loadError: null,
		viewComments: [],
		composer: null,
		onextendcomment: () => {},
		linesHistory: () => null,
		onblockcontextmenu: () => {},
		refreshToken: 0,
		...overrides,
	};
}

/** The viewer in a pane 900 by 600, where rows 18 high show a window of the
 *  lines. */
export async function showDiffViewer(overrides: Partial<DiffViewerProps> = {}) {
	stubLayout({ width: 900, height: 600 });
	onTestFinished(restoreLayout);
	const shown = render(DiffViewer, {
		props: diffViewerProps(overrides),
		context: clockContext(),
	});
	await repliesShown();

	return shown;
}
