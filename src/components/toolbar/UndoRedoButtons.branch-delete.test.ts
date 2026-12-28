import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";

import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { aMerge } from "../../__tests__/helpers/operations.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import {
	showUndoButtons,
	undoButtonsHost,
} from "../../__tests__/helpers/toolbar/undo-buttons.js";
import {
	answerUndo,
	DELETED_AGAIN,
	showUndoOnHead,
	TOPIC,
	undoThenRedo,
} from "../../__tests__/helpers/toolbar/undone-deletion.js";
import type { CommandError } from "../../lib/command-replies.js";
import {
	pendingRedo,
	recordDeletion,
	takeDeletion,
} from "../../lib/refs/undo-redo.svelte.js";
import UndoRedoButtons from "./UndoRedoButtons.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = undoButtonsHost();
});

describe(UndoRedoButtons, () => {
	describe("undo of a branch delete", () => {
		it("puts a deleted branch back on Undo while HEAD has not moved since", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			const { undo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({
					message: "Restored branch topic",
					kind: "success",
				}),
			);
			expect(host.sent("restore_branch")).toEqual([
				{ path: "/test/repo", deletion: 7, seenHeadOid: "head-commit" },
			]);
			expect(host.sent("undo_commit")).toEqual([]);
		});

		it("takes back a commit made since the delete first", async () => {
			recordDeletion("/test/repo", { ...TOPIC, head_oid: "before-the-commit" });
			answerUndo(host);
			const { undo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() => expect(host.sent("undo_commit")).toHaveLength(1));
			expect(host.sent("restore_branch")).toEqual([]);
		});

		it("takes back a commit that landed after the buttons last looked", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			const { undo } = await showUndoOnHead();
			answerUndo(host, { head: "a-commit-just-made" });

			await fireEvent.click(undo);

			await waitFor(() => expect(host.sent("undo_commit")).toHaveLength(1));
			expect(host.sent("restore_branch")).toEqual([]);
		});

		it("puts the branch back once what moved HEAD since cannot be undone", async () => {
			recordDeletion("/test/repo", { ...TOPIC, head_oid: "before-the-pull" });
			answerUndo(host, { commitUndoable: false });
			const { undo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() => expect(host.sent("restore_branch")).toHaveLength(1));
		});

		it("puts back a branch deleted while HEAD had no commit, and offers to delete it again", async () => {
			recordDeletion("/test/repo", { ...TOPIC, head_oid: null });
			answerUndo(host, { commitUndoable: false, head: null });
			const { undo, redo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() => expect(redo).toBeEnabled());
			expect(host.sent("restore_branch")).toEqual([
				{ path: "/test/repo", deletion: 7, seenHeadOid: null },
			]);
		});

		it.each(["commit_to_undo", "head_oid"] as const)(
			"takes nothing back and says why when %s fails as it is pressed",
			async (read) => {
				recordDeletion("/test/repo", {
					...TOPIC,
					head_oid: "before-the-commit",
				});
				answerUndo(host);
				const { undo } = await showUndoOnHead();
				host.refuses(read, { code: "io_error", message: "disk not ready" });

				await fireEvent.click(undo);

				await waitFor(() => expect(errorsShown()).toEqual(["disk not ready"]));
				expect(host.sent("restore_branch")).toEqual([]);
				expect(host.sent("undo_commit")).toEqual([]);
			},
		);

		it("offers nothing while where HEAD is cannot be read", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			host.refuses("head_oid", { code: "io_error", message: "disk not ready" });

			showUndoButtons({ shownHeadOid: "head-commit" });
			await repliesShown();

			expect(screen.getByRole("button", { name: "Undo" })).toBeDisabled();
		});

		it("names the branch Undo will put back", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			const { undo } = await showUndoOnHead();

			expect(tooltipOver(undo)).toBe("Undo delete of branch topic");
		});

		it("names the branch Redo will delete again", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			const { undo, redo } = await showUndoOnHead();
			await fireEvent.click(undo);
			await waitFor(() => expect(redo).toBeEnabled());

			expect(tooltipOver(redo)).toBe("Redo delete of branch topic");
		});

		it("puts the branch back once when Undo is pressed twice", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			const restore = host.holdNextReply("restore_branch");
			const { undo } = await showUndoOnHead();

			await fireEvent.click(undo);
			await fireEvent.click(undo);
			restore.release();

			await waitFor(() => expect(undo).toBeEnabled());
			expect(host.sent("restore_branch")).toHaveLength(1);
			expect(host.sent("undo_commit")).toEqual([]);
		});

		it("offers to delete the branch again while a merge is in progress", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			host.seedResponse("get_operation_state", aMerge());
			const { undo, redo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() => expect(redo).toBeEnabled());
		});

		it("deletes the branch again on Redo", async () => {
			await undoThenRedo(host);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({
					message: "Deleted branch topic (was 5f3c2a1)",
					kind: "success",
				}),
			);
			expect(host.sent("redo_branch_delete")).toEqual([
				{ path: "/test/repo", branchName: "topic", expectedTip: TOPIC.tip },
			]);
		});

		it("offers the delete Redo made to Undo", async () => {
			await undoThenRedo(host);

			await waitFor(() => expect(toastsShown()).toHaveLength(2));
			expect(takeDeletion("/test/repo")).toEqual(DELETED_AGAIN);
		});

		it("keeps the delete for another try when HEAD moved as Undo was pressed", async () => {
			const message =
				"HEAD has moved since Undo was pressed, so nothing was undone";
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			host.refuses("restore_branch", { code: "undo_stale", message });
			const { undo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({ message, kind: "error" }),
			);
			expect(takeDeletion("/test/repo")).toEqual(TOPIC);
		});

		it("keeps the delete for another try when the restore fails otherwise", async () => {
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			host.refuses("restore_branch", {
				code: "git_locked",
				message: "config is locked",
			});
			const { undo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({
					message: "Could not undo: config is locked",
					kind: "error",
				}),
			);
			expect(takeDeletion("/test/repo")).toEqual(TOPIC);
		});

		it.each<[string, CommandError["code"]]>([
			["a branch made since has taken its name", "branch_exists"],
			["the repository no longer has its commit", "restore_missing"],
		])("drops a delete once %s", async (_, code) => {
			const message = `refused with ${code}`;
			recordDeletion("/test/repo", TOPIC);
			answerUndo(host);
			host.refuses("restore_branch", { code, message });
			const { undo } = await showUndoOnHead();

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({ message, kind: "error" }),
			);
			expect(takeDeletion("/test/repo")).toBeNull();
		});

		it.each<[string, CommandError["code"]]>([
			["the branch is already gone", "redo_missing"],
			["the branch has moved since the undo", "redo_stale"],
			["the branch is checked out here", "cannot_delete_head"],
			["a worktree uses the branch", "worktree_changed"],
		])("drops a redo once %s", async (_, code) => {
			const message = `refused with ${code}`;

			host.refusesNext("redo_branch_delete", { code, message });

			await undoThenRedo(host);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({ message, kind: "error" }),
			);
			expect(pendingRedo("/test/repo")).toBeNull();
		});

		it("keeps a redo the backend could not finish for another try", async () => {
			host.refusesNext("redo_branch_delete", {
				code: "git_locked",
				message: "config is locked",
			});

			const { redo } = await undoThenRedo(host);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({
					message: "Could not redo: config is locked",
					kind: "error",
				}),
			);
			expect(redo).toBeEnabled();
		});
	});
});
