import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import UndoRedoButtons from "../../../components/toolbar/UndoRedoButtons.svelte";
import { buttonNamed } from "../button-named.js";
import { clockContext } from "../clock-context.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import { emptyUndoHistory } from "../undo-history.js";
import type { LinearHistory } from "./linear-history.js";

const REPO = "/test/repo";

export function undoButtonsHost(): RepositoryReadHost {
	emptyUndoHistory(REPO);
	const host = RepositoryReadHost.untilTestEnds();
	host.accepts("redo_commit");

	return host;
}

export function showUndoButtons(
	overrides: Partial<ComponentProps<typeof UndoRedoButtons>> = {},
) {
	return render(UndoRedoButtons, {
		props: { repoPath: REPO, shownHeadOid: null, ...overrides },
		context: clockContext(),
	});
}

/** Repaints the buttons with the tip each finished undo or redo leaves. */
export function showButtonsOver(history: LinearHistory) {
	const view = showUndoButtons({ shownHeadOid: history.tip });
	history.repaint = (tip) => void view.rerender({ shownHeadOid: tip });

	return { undo: buttonNamed("Undo"), redo: buttonNamed("Redo") };
}
