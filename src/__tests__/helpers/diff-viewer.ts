import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { onTestFinished } from "vitest";
import DiffViewer from "../../components/diff/DiffViewer.svelte";
import { CollapsedFiles } from "../../lib/diff/collapsed-files.svelte.js";
import { sidesOf } from "../../lib/files/diff-sides.js";
import { clockContext } from "./clock-context.js";
import { hunksWith } from "./diff-hunks.js";
import { loadWith } from "./diff-load.js";
import { preferencesWith } from "./diff-preferences.js";
import { threadsWith } from "./diff-threads.js";
import { restoreLayout, stubLayout } from "./layout-stub.js";
import { nothingDrawn } from "./nothing-drawn.js";
import { noAuthors } from "./plain-layout.js";
import { repliesShown } from "./replies-shown.js";

export type DiffViewerProps = ComponentProps<typeof DiffViewer>;

/** An unstaged diff in inline hunks. A test names the files, and only the other
 *  props its behavior turns on. */
function diffViewerProps(
	overrides: Partial<DiffViewerProps> = {},
): DiffViewerProps {
	return {
		takesComments: true,
		threads: threadsWith({}),
		contentMode: "hunk",
		preferences: preferencesWith({}),
		renderMode: "source",
		activeMatch: null,
		fileDiffs: [],
		commitDetail: null,
		selectedPath: overrides.fileDiffs?.[0]?.path ?? "README.md",
		diffKind: "unstaged",
		hunks: hunksWith({}),
		keysActive: true,
		collapsed: new CollapsedFiles(() => []),
		authors: noAuthors,
		sides: sidesOf({ kind: "unstaged", commit: null }),
		subject: "",
		repoPath: "/repo",
		oncommentfullfile: () => {},
		children: nothingDrawn,
		openAt: null,
		emptyCommit: false,
		load: loadWith({}),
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
