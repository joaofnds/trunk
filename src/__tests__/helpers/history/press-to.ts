import type { ShownFile } from "../../../lib/files/shown-file.js";
import type {
	HistoryScope,
	Pressed,
	PressStart,
	PressStep,
} from "../../../lib/history/file-history.js";
import type { PressTarget } from "../../../lib/history/history-press.svelte.js";
import type { FakeFileHistories } from "./fake-file-histories.js";

export function pressTo(
	histories: FakeFileHistories,
	scope: HistoryScope,
): PressTarget {
	const { commit, path, lines } = scope;
	const file: ShownFile = { side: { type: "commit", oid: commit }, path };
	if (lines === undefined) {
		histories.seedStarts(file, [{ commit, path, change: commit }]);
		return { kind: "file", shown: file };
	}

	const shown = { ...file, lines, shownId: null, ignoreWhitespace: false };
	histories.seedPress(shown, {
		status: "pressed",
		steps: [],
		starts: [{ commit, path, lines }],
	});

	return { kind: "lines", shown };
}

export const UNSTAGED: PressStep = { change: "unstaged" };

function pressStartAt({ commit, path, lines }: HistoryScope): PressStart {
	return { commit, path, lines: lines ?? null };
}

export function pressedTo(
	starts: readonly HistoryScope[],
	steps: readonly PressStep[] = [UNSTAGED],
): Pressed {
	return { status: "pressed", steps, starts: starts.map(pressStartAt) };
}
