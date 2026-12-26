import { render } from "@testing-library/svelte";
import { type ComponentProps, tick } from "svelte";
import DiffToolbar from "../../../components/diff/DiffToolbar.svelte";
import { PLAIN_DETECTION } from "../../../lib/history/blame-options.js";
import { reportWidthOf } from "../fake-resize-observer.js";
import { modesWith } from "./diff-modes.js";
import { preferencesWith } from "./diff-preferences.js";
import { shownFile } from "./shown-file-header.js";

export const MAIN_FILE = shownFile("src/main.rs");

export const toolbarProps = {
	shown: MAIN_FILE,
	preferences: preferencesWith({}),
	modes: modesWith({}),
	takesComments: true,
	staging: false,
	onstaging: () => {},
	oncommentfile: () => {},
	onclose: () => {},
	navigation: null,
	commentTally: null,
	authors: {
		blame: null,
		detection: PLAIN_DETECTION,
		changeDetection: () => {},
		retryBlame: () => {},
	},
	fileHistory: null,
	backLabel: null,
};

export async function showToolbarAt(
	width: number,
	props: Partial<ComponentProps<typeof DiffToolbar>>,
) {
	const toolbar = reportWidthOf(
		(target) => target.classList.contains("toolbar"),
		width,
	);
	render(DiffToolbar, {
		props: { ...toolbarProps, ...props },
	});
	await tick();
	return toolbar;
}
