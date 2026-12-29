import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { expect } from "vitest";
import UndoRedoButtons from "../../../components/toolbar/UndoRedoButtons.svelte";
import type { CommandError } from "../../../lib/command-replies.js";
import { pushRedo } from "../../../lib/refs/undo-redo.svelte.js";
import { buttonNamed } from "../button-named.js";
import { clockContext } from "../clock-context.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import { toastsShown } from "../shown-toasts.js";
import { emptyUndoHistory, TO_UNDO } from "../undo-history.js";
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

export function showButtonsOver(history: LinearHistory) {
	const view = showUndoButtons({ shownHeadOid: history.tip });
	history.repaint = (tip) => void view.rerender({ shownHeadOid: tip });

	return { undo: buttonNamed("Undo"), redo: buttonNamed("Redo") };
}

export function pressUndoKey(
	target: Element,
	chord: { key: string; shiftKey?: boolean; repeat?: boolean },
	modifier: "metaKey" | "ctrlKey" = "metaKey",
) {
	return fireEvent.keyDown(target, { ...chord, [modifier]: true });
}

const UNDONE = {
	head_oid: "parent",
	undone_oid: "head-commit",
	next_to_undo: TO_UNDO,
};

export function showUndoable(host: RepositoryReadHost) {
	host.seedResponse("commit_to_undo", TO_UNDO);
	host.seedResponse("head_oid", "head-commit");
	host.seedResponse("undo_commit", UNDONE);
	const view = showUndoButtons({ shownHeadOid: "head-commit" });

	return { view, undo: screen.getByRole("button", { name: "Undo" }) };
}

export async function redoFailingWith(
	host: RepositoryReadHost,
	error: CommandError,
) {
	host.refuses("redo_commit", error);
	host.seedResponse("head_oid", "abc123");
	pushRedo("/test/repo", {
		kind: "commit",
		undone: TO_UNDO,
		undoneOid: "c2",
		headOid: "abc123",
	});
	showUndoButtons();
	const redoButton = await waitFor(() => {
		const button = screen.getByRole("button", { name: "Redo" });
		expect(button).toBeEnabled();

		return button;
	});
	await fireEvent.click(redoButton);
	await waitFor(() =>
		expect(toastsShown()).toContainEqual({
			message: error.message,
			kind: "error",
		}),
	);
}
