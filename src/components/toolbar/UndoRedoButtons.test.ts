import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	showUndoButtons,
	undoButtonsHost,
} from "../../__tests__/helpers/undo-buttons.js";
import type { TrunkError } from "../../lib/invoke.js";
import { pendingRedo, pushRedo } from "../../lib/refs/undo-redo.svelte.js";
import UndoRedoButtons from "./UndoRedoButtons.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = undoButtonsHost();
});

describe("the Undo button", () => {
	let view: ReturnType<typeof showUndoButtons>;

	const UNDONE = { head_oid: "parent", undone_oid: "head-commit" };

	function renderUndoable() {
		host.seedResponse("check_undo_available", true);
		host.seedResponse("head_oid", "head-commit");
		host.seedResponse("undo_commit", UNDONE);
		view = showUndoButtons({ shownHeadOid: "head-commit" });
		return screen.getByRole("button", { name: "Undo" });
	}

	it("aims Undo at the commit the graph shows, not where HEAD has moved since", async () => {
		const undo = renderUndoable();
		await waitFor(() => expect(undo).toBeEnabled());
		// A pull lands a commit the graph has not drawn yet.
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
		const undo = renderUndoable();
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
		const undo = renderUndoable();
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
		const undo = renderUndoable();
		await waitFor(() => expect(undo).toBeEnabled());

		await view.rerender({ shownHeadOid: null });

		expect(undo).toBeDisabled();
	});

	it("undoes one commit when Undo is pressed twice", async () => {
		host.holdNextReply("undo_commit");
		const undo = renderUndoable();
		await waitFor(() => expect(undo).toBeEnabled());

		await fireEvent.click(undo);
		await waitFor(() => expect(host.count("undo_commit")).toBe(1));
		await fireEvent.click(undo);

		expect(host.count("undo_commit")).toBe(1);
	});

	it("undoes again once the first undo settles", async () => {
		host.refusesNext("undo_commit", { code: "git_error", message: "not yet" });
		const undo = renderUndoable();
		await waitFor(() => expect(undo).toBeEnabled());
		await fireEvent.click(undo);
		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "not yet",
				kind: "error",
			}),
		);

		await fireEvent.click(undo);

		await waitFor(() => expect(host.count("undo_commit")).toBe(2));
	});

	it("keeps Undo live in another repository while one undoes", async () => {
		host.holdNextReply("undo_commit");
		const undo = renderUndoable();
		await waitFor(() => expect(undo).toBeEnabled());
		await fireEvent.click(undo);

		await view.rerender({ repoPath: "/other/repo" });

		await waitFor(() => expect(undo).toBeEnabled());
	});

	it("records an undo under the repository it ran in", async () => {
		const running = host.holdNextReply("undo_commit");
		const undo = renderUndoable();
		await waitFor(() => expect(undo).toBeEnabled());
		await fireEvent.click(undo);
		await view.rerender({ repoPath: "/other/repo" });

		running.release({
			head_oid: "parent",
			undone_oid: "undone",
		});

		await waitFor(() =>
			expect(pendingRedo("/test/repo")).toEqual({
				kind: "commit",
				undoneOid: "undone",
				headOid: "parent",
				repoPath: "/test/repo",
			}),
		);
	});

	it("tells the user why the undo failed", async () => {
		host.refusesNext("undo_commit", {
			code: "git_error",
			message: "HEAD has no parent",
		});
		const undo = renderUndoable();
		await waitFor(() => expect(undo).toBeEnabled());

		await fireEvent.click(undo);

		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "HEAD has no parent",
				kind: "error",
			}),
		);
	});

	it("admits one undo-state read and one catch-up while repo events continue", async () => {
		const scheduler = new FakeScheduler();
		const first = host.holdNextReply("check_undo_available");

		render(UndoRedoButtons, {
			props: { repoPath: "/test/repo", shownHeadOid: null },
			context: clockContext(scheduler),
		});
		await waitFor(() => expect(host.count("check_undo_available")).toBe(1));

		for (let index = 0; index < 5; index += 1) {
			await host.emitRepoChanged({ repo: "/test/repo", paths: [] });
			scheduler.advanceBy(200);
		}
		expect(host.count("check_undo_available")).toBe(1);

		first.release(false);
		await waitFor(() => expect(scheduler.pending).toBe(1));
		scheduler.advanceBy(200);
		await waitFor(() => expect(host.count("check_undo_available")).toBe(2));
	});
});

describe("the Redo button", () => {
	it("disables Redo when redo stack is empty", () => {
		showUndoButtons();

		const redoBtn = screen.getByRole("button", { name: "Redo" });
		expect(redoBtn).toBeDisabled();
	});

	it("offers Redo while HEAD is still where the undo left it", async () => {
		host.seedResponse("head_oid", "abc123");
		pushRedo({
			kind: "commit",
			undoneOid: "c2",
			headOid: "abc123",
			repoPath: "/test/repo",
		});

		showUndoButtons();

		await waitFor(() =>
			expect(screen.getByRole("button", { name: "Redo" })).toBeEnabled(),
		);
	});

	it("withholds Redo once HEAD has moved off the position the entry names", async () => {
		host.seedResponse("head_oid", "moved-elsewhere");
		pushRedo({
			kind: "commit",
			undoneOid: "c2",
			headOid: "abc123",
			repoPath: "/test/repo",
		});

		showUndoButtons();

		await waitFor(() =>
			expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled(),
		);
	});

	// A tab can be pointed at another repository without remounting, and two
	// clones share every oid. Position alone would call that a match and move the
	// incoming repository's branch onto the outgoing one's undone commit.
	it("withholds Redo in a different repository sitting at the same commit", async () => {
		host.seedResponse("head_oid", "abc123");
		pushRedo({
			kind: "commit",
			undoneOid: "c2",
			headOid: "abc123",
			repoPath: "/a/clone",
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

	it("sends the entry's position and repository on redo, so the backend can refuse a stale one", async () => {
		host.seedResponse("head_oid", "abc123");
		pushRedo({
			kind: "commit",
			undoneOid: "c2",
			headOid: "abc123",
			repoPath: "/test/repo",
		});

		showUndoButtons();

		const redoBtn = await waitFor(() => {
			const btn = screen.getByRole("button", { name: "Redo" });
			expect(btn).toBeEnabled();
			return btn;
		});
		await fireEvent.click(redoBtn);

		await waitFor(() =>
			expect(host.sent("redo_commit")).toContainEqual({
				path: "/test/repo",
				undoneOid: "c2",
				expectedHeadOid: "abc123",
				expectedRepoPath: "/test/repo",
			}),
		);
	});

	/** Render a Toolbar holding one redo entry whose `redo_commit` fails with
	 *  `error`, click Redo, and wait for the failure's toast. */
	async function redoFailingWith(error: TrunkError) {
		host.refuses("redo_commit", error);
		host.seedResponse("head_oid", "abc123");
		pushRedo({
			kind: "commit",
			undoneOid: "c2",
			headOid: "abc123",
			repoPath: "/test/repo",
		});
		showUndoButtons();
		const redoBtn = await waitFor(() => {
			const btn = screen.getByRole("button", { name: "Redo" });
			expect(btn).toBeEnabled();
			return btn;
		});
		await fireEvent.click(redoBtn);
		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: error.message,
				kind: "error",
			}),
		);
	}

	it("shows git's whole output and keeps the redo when git fails it", async () => {
		await redoFailingWith({
			code: "redo_error",
			message:
				"fatal: Unable to create '/test/repo/.git/index.lock': File exists.",
		});

		expect(pendingRedo("/test/repo")).toEqual({
			kind: "commit",
			undoneOid: "c2",
			headOid: "abc123",
			repoPath: "/test/repo",
		});
		expect(screen.getByRole("button", { name: "Redo" })).toBeEnabled();
	});

	it("clears the failure once a retried redo succeeds", async () => {
		await redoFailingWith({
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
		await redoFailingWith({
			code: "redo_missing",
			message: "The commit this redo restores is no longer in the repository",
		});

		expect(pendingRedo("/test/repo")).toBeNull();
		expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled();
	});
});
