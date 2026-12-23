import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import UndoRedoButtons from "../../components/toolbar/UndoRedoButtons.svelte";
import { _resetToasts } from "../../lib/toast.svelte.js";
import { _resetHistory } from "../../lib/undo-redo.svelte.js";
import { RepositoryReadHost } from "./repository-read-host.js";

/** The machine the undo buttons run on until the test ends, with nothing to undo
 *  or redo yet. */
export function undoButtonsHost(): RepositoryReadHost {
	_resetToasts();
	_resetHistory();
	const host = RepositoryReadHost.untilTestEnds();
	host.accepts("redo_commit");

	return host;
}

/** Shows the undo buttons of a repository whose graph shows no HEAD yet, save
 *  what a test names. */
export function showUndoButtons(
	overrides: Partial<ComponentProps<typeof UndoRedoButtons>> = {},
) {
	return render(UndoRedoButtons, {
		props: { repoPath: "/test/repo", shownHeadOid: null, ...overrides },
	});
}
