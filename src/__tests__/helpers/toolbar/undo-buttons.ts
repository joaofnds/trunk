import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import UndoRedoButtons from "../../../components/toolbar/UndoRedoButtons.svelte";
import { clockContext } from "../clock-context.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import { emptyUndoHistory } from "../undo-history.js";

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
