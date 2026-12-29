import { fireEvent, render, screen } from "@testing-library/svelte";
import type { FileDiff } from "../../../lib/command-replies.js";
import { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import type { PanelDiff } from "../../../lib/diff/panel-diff.js";
import { clockContext } from "../clock-context.js";
import DiffPanel from "./controlled-diff-panel.svelte";
import { shiftDiffLines, testDiff } from "./diff-panel-files.js";
import { diffProps } from "./shown-diff.js";

const shifted = shiftDiffLines(testDiff, 2);

export const foldedFile: FileDiff = {
	...shifted,
	hunks: [{ ...shifted.hunks[0], header: "@@ -3,3 +3,4 @@" }],
};

export function openFolded(
	load: PanelDiff["fullFile"],
	layout: "inline" | "split" = "inline",
	source = foldedFile,
) {
	const diffPreferences = new DiffPreferences();
	diffPreferences.layoutMode.choose(layout);

	return render(DiffPanel, {
		props: diffProps({
			diffPreferences,
			file: source,
			kind: "unstaged",
			repoPath: "/repo",
			fullFile: load,
		}),
		context: clockContext(),
	});
}

export function unfoldAbove() {
	return fireEvent.click(
		screen.getByRole("button", { name: "Show 2 unchanged lines above" }),
	);
}
