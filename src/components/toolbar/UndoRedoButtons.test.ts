import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { aMerge } from "../../__tests__/helpers/operations.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	redoFailingWith,
	showUndoable,
	showUndoButtons,
	undoButtonsHost,
} from "../../__tests__/helpers/toolbar/undo-buttons.js";
import { TO_UNDO } from "../../__tests__/helpers/undo-history.js";
import { pendingRedo, pushRedo } from "../../lib/refs/undo-redo.svelte.js";
import UndoRedoButtons from "./UndoRedoButtons.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = undoButtonsHost();
});

describe(UndoRedoButtons, () => {
	describe("the Undo button", () => {
		it("names the commit it will take back", async () => {
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());

			expect(tooltipOver(undo)).toBe('Undo commit "Add the parser"');
		});

		it("aims Undo at the commit the graph shows, not where HEAD has moved since", async () => {
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			host.seedResponse("head_oid", "pulled");

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(host.sent("undo_commit")).toContainEqual({
					path: "/test/repo",
					expectedHeadOid: "head-commit",
				}),
			);
		});

		it("aims Undo at a commit as soon as the graph shows it", async () => {
			const { undo, view } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			await view.rerender({ shownHeadOid: "revert" });

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(host.sent("undo_commit")).toContainEqual({
					path: "/test/repo",
					expectedHeadOid: "revert",
				}),
			);
		});

		it("clears the failure once a retried undo succeeds", async () => {
			host.refusesNext("undo_commit", {
				code: "undo_error",
				message: "refused",
			});
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			await fireEvent.click(undo);
			await waitFor(() =>
				expect(toastsShown()).toContainEqual(
					expect.objectContaining({ kind: "error" }),
				),
			);

			await fireEvent.click(undo);

			await waitFor(() => expect(host.count("undo_commit")).toBe(2));
			await waitFor(() =>
				expect(toastsShown()).not.toContainEqual(
					expect.objectContaining({ kind: "error" }),
				),
			);
		});

		it("offers no Undo before the graph shows a HEAD", async () => {
			const { undo, view } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());

			await view.rerender({ shownHeadOid: null });

			expect(undo).toBeDisabled();
		});

		it("names the commit it will take back next once one is undone", async () => {
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			host.seedResponse("undo_commit", {
				head_oid: "parent",
				undone_oid: "head-commit",
				next_to_undo: { summary: "Start the parser" },
			});

			await fireEvent.click(undo);

			await waitFor(() => expect(undo).toBeEnabled());
			expect(tooltipOver(undo)).toBe('Undo commit "Start the parser"');
		});

		it("offers no second Undo where the commit beneath was not made by a commit", async () => {
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			host.seedResponse("undo_commit", {
				head_oid: "parent",
				undone_oid: "head-commit",
				next_to_undo: null,
			});

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(screen.getByRole("button", { name: "Redo" })).toBeEnabled(),
			);
			expect(undo).toBeDisabled();
		});

		it("undoes one commit when Undo is pressed twice", async () => {
			host.holdNextReply("undo_commit");
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());

			await fireEvent.click(undo);
			await waitFor(() => expect(host.count("undo_commit")).toBe(1));
			await fireEvent.click(undo);

			expect(host.count("undo_commit")).toBe(1);
		});

		it("undoes again once the first undo settles", async () => {
			host.refusesNext("undo_commit", {
				code: "git_error",
				message: "not yet",
			});
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			await fireEvent.click(undo);
			await waitFor(() =>
				expect(toastsShown()).toContainEqual({
					message: "Could not undo: not yet",
					kind: "error",
				}),
			);

			await fireEvent.click(undo);

			await waitFor(() => expect(host.count("undo_commit")).toBe(2));
		});

		it("keeps Undo live in another repository while one undoes", async () => {
			host.holdNextReply("undo_commit");
			const { undo, view } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			await fireEvent.click(undo);

			await view.rerender({ repoPath: "/other/repo" });

			await waitFor(() => expect(undo).toBeEnabled());
		});

		it("records an undo under the repository it ran in", async () => {
			const running = host.holdNextReply("undo_commit");
			const { undo, view } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());
			await fireEvent.click(undo);
			await view.rerender({ repoPath: "/other/repo" });

			running.release({
				head_oid: "parent",
				undone_oid: "undone",
				next_to_undo: null,
			});

			await waitFor(() =>
				expect(pendingRedo("/test/repo")).toEqual({
					kind: "commit",
					undone: TO_UNDO,
					undoneOid: "undone",
					headOid: "parent",
				}),
			);
		});

		it("tells the user why the undo failed", async () => {
			host.refusesNext("undo_commit", {
				code: "git_error",
				message: "HEAD has no parent",
			});
			const { undo } = showUndoable(host);
			await waitFor(() => expect(undo).toBeEnabled());

			await fireEvent.click(undo);

			await waitFor(() =>
				expect(toastsShown()).toContainEqual({
					message: "Could not undo: HEAD has no parent",
					kind: "error",
				}),
			);
		});

		it("admits one undo-state read and one catch-up while repo events continue", async () => {
			const scheduler = new FakeScheduler();
			const first = host.holdNextReply("commit_to_undo");

			render(UndoRedoButtons, {
				props: { repoPath: "/test/repo", shownHeadOid: null },
				context: clockContext(scheduler),
			});
			await waitFor(() => expect(host.count("commit_to_undo")).toBe(1));

			for (let index = 0; index < 5; index += 1) {
				await host.emitRepoChanged("/test/repo");
				scheduler.advanceBy(200);
			}
			expect(host.count("commit_to_undo")).toBe(1);

			first.release(null);
			await waitFor(() => expect(scheduler.pending).toBe(1));
			scheduler.advanceBy(200);
			await waitFor(() => expect(host.count("commit_to_undo")).toBe(2));
		});
	});

	describe("the Redo button", () => {
		it("names the commit it will put back", async () => {
			host.seedResponse("head_oid", "abc123");
			pushRedo("/test/repo", {
				kind: "commit",
				undone: TO_UNDO,
				undoneOid: "c2",
				headOid: "abc123",
			});
			showUndoButtons();
			const redo = screen.getByRole("button", { name: "Redo" });
			await waitFor(() => expect(redo).toBeEnabled());

			expect(tooltipOver(redo)).toBe('Redo commit "Add the parser"');
		});

		it("disables Redo when redo stack is empty", () => {
			showUndoButtons();

			const redoButton = screen.getByRole("button", { name: "Redo" });
			expect(redoButton).toBeDisabled();
		});

		it("offers Redo while HEAD is still where the undo left it", async () => {
			host.seedResponse("head_oid", "abc123");
			pushRedo("/test/repo", {
				kind: "commit",
				undone: TO_UNDO,
				undoneOid: "c2",
				headOid: "abc123",
			});

			showUndoButtons();

			await waitFor(() =>
				expect(screen.getByRole("button", { name: "Redo" })).toBeEnabled(),
			);
		});

		it("withholds Redo once HEAD has moved off the position the entry names", async () => {
			host.seedResponse("head_oid", "moved-elsewhere");
			pushRedo("/test/repo", {
				kind: "commit",
				undone: TO_UNDO,
				undoneOid: "c2",
				headOid: "abc123",
			});

			showUndoButtons();

			await waitFor(() =>
				expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled(),
			);
		});

		it("withholds a commit's Redo while an operation is in progress", async () => {
			host.seedResponse("head_oid", "abc123");
			host.seedResponse("get_operation_state", aMerge());
			pushRedo("/test/repo", {
				kind: "commit",
				undone: TO_UNDO,
				undoneOid: "c2",
				headOid: "abc123",
			});

			showUndoButtons();

			await repliesShown();
			expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled();
		});

		it("withholds Redo in a different repository sitting at the same commit", async () => {
			host.seedResponse("head_oid", "abc123");
			pushRedo("/a/clone", {
				kind: "commit",
				undone: TO_UNDO,
				undoneOid: "c2",
				headOid: "abc123",
			});

			showUndoButtons({ repoPath: "/another/clone" });

			// Redo starts disabled and the poll is what could turn it on, so waiting
			// for the answer to land is what makes this assertion mean anything.
			await waitFor(() =>
				expect(host.sent("head_oid")).toContainEqual({
					path: "/another/clone",
				}),
			);
			await tick();
			expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled();
		});

		it("sends the entry's position on redo, so the backend can refuse a stale one", async () => {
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
				expect(host.sent("redo_commit")).toContainEqual({
					path: "/test/repo",
					undoneOid: "c2",
					expectedHeadOid: "abc123",
				}),
			);
		});

		it("shows git's whole output and keeps the redo when git fails it", async () => {
			await redoFailingWith(host, {
				code: "redo_error",
				message:
					"fatal: Unable to create '/test/repo/.git/index.lock': File exists.",
			});

			expect(pendingRedo("/test/repo")).toEqual({
				kind: "commit",
				undone: TO_UNDO,
				undoneOid: "c2",
				headOid: "abc123",
			});
			expect(screen.getByRole("button", { name: "Redo" })).toBeEnabled();
		});

		it("clears the failure once a retried redo succeeds", async () => {
			await redoFailingWith(host, {
				code: "redo_error",
				message: "index.lock exists",
			});
			host.accepts("redo_commit");

			await fireEvent.click(screen.getByRole("button", { name: "Redo" }));

			await waitFor(() => expect(pendingRedo("/test/repo")).toBeNull());
			await waitFor(() =>
				expect(toastsShown()).not.toContainEqual(
					expect.objectContaining({ kind: "error" }),
				),
			);
		});

		it("withdraws a redo whose commit the repository no longer has", async () => {
			await redoFailingWith(host, {
				code: "redo_missing",
				message: "The commit this redo restores is no longer in the repository",
			});

			expect(pendingRedo("/test/repo")).toBeNull();
			expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled();
		});
	});
});
