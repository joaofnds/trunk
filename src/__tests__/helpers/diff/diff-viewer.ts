import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { clockContext } from "../clock-context.js";
import { stubLayout } from "../layout-stub.js";
import { nothingDrawn } from "../nothing-drawn.js";
import { repliesShown } from "../replies-shown.js";
import { ALL_OPEN } from "./comment-offers.js";
import DiffViewer from "./controlled-diff-viewer.svelte";
import { hunksWith } from "./diff-hunks.js";
import { preferencesWith } from "./diff-preferences.js";
import { threadsWith } from "./diff-threads.js";
import { FakeFullFileCommands } from "./fake-full-file-commands.js";
import { noAuthors } from "./plain-layout.js";

export type DiffViewerProps = ComponentProps<typeof DiffViewer>;

function diffViewerProps(
	overrides: Partial<DiffViewerProps> = {},
): DiffViewerProps {
	return {
		commentOffers: ALL_OPEN,
		threads: threadsWith({}),
		contentMode: "hunk",
		preferences: preferencesWith({}),
		renderMode: "source",
		activeMatch: null,
		kind: "unstaged",
		hunks: hunksWith({}),
		keysActive: true,
		authors: noAuthors,
		repoPath: "/repo",
		fullFileCommands: new FakeFullFileCommands(),
		children: nothingDrawn,
		openAt: null,
		composer: null,
		onblockcontextmenu: () => {},
		refreshToken: 0,
		...overrides,
	};
}

export async function showDiffViewer(overrides: Partial<DiffViewerProps> = {}) {
	stubLayout({ width: 900, height: 600 });
	const shown = render(DiffViewer, {
		props: diffViewerProps(overrides),
		context: clockContext(),
	});
	await repliesShown();

	return shown;
}
