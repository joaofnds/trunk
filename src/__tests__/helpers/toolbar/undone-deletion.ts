import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { expect } from "vitest";
import type { DeletedBranch } from "../../../lib/command-replies.js";
import { recordDeletion } from "../../../lib/refs/undo-redo.svelte.js";
import { aBranchName } from "../git-names.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { TO_UNDO } from "../undo-history.js";
import { showUndoButtons } from "./undo-buttons.js";

export const TOPIC: DeletedBranch = {
	deletion: 7,
	name: aBranchName("topic"),
	tip: "5f3c2a1b9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b",
	head_oid: "head-commit",
};

export const DELETED_AGAIN: DeletedBranch = { ...TOPIC, deletion: 8 };

export function answerUndo(
	host: RepositoryReadHost,
	{ commitUndoable = true, head = "head-commit" as string | null } = {},
) {
	host.seedResponse("commit_to_undo", commitUndoable ? TO_UNDO : null);
	host.seedResponse("head_oid", head);
	host.accepts("restore_branch");
	host.seedResponse("redo_branch_delete", DELETED_AGAIN);
	host.seedResponse("undo_commit", {
		head_oid: "parent",
		undone_oid: "head-commit",
		next_to_undo: null,
	});
}

export async function showUndoOnHead() {
	showUndoButtons({ shownHeadOid: "head-commit" });
	const undo = screen.getByRole("button", { name: "Undo" });
	await waitFor(() => expect(undo).toBeEnabled());

	return { undo, redo: screen.getByRole("button", { name: "Redo" }) };
}

export async function undoThenRedo(host: RepositoryReadHost) {
	recordDeletion("/test/repo", TOPIC);
	answerUndo(host);
	const { undo, redo } = await showUndoOnHead();
	await fireEvent.click(undo);
	await waitFor(() => expect(redo).toBeEnabled());
	await fireEvent.click(redo);

	return { undo, redo };
}
