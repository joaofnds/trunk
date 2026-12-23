import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { LinearHistory } from "../__tests__/helpers/linear-history.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { CHECKOUT_CONFLICT_MESSAGE } from "../lib/checkout.js";
import type { DeletedBranch } from "../lib/command-replies.js";
import type { TrunkError } from "../lib/invoke.js";
import {
	createRemoteState,
	type RemoteState,
} from "../lib/remote-state.svelte.js";
import { SCHEDULER } from "../lib/scheduler.js";
import { saveStash } from "../lib/stash-actions.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";
import {
	_resetHistory,
	lastDeletion,
	pendingRedo,
	pushRedo,
	recordDeletion,
} from "../lib/undo-redo.svelte.js";
import { setUpdateFrozen } from "../lib/updates-lifecycle.js";
import Toolbar from "./Toolbar.svelte";

function toasted(): { message: string; kind: string }[] {
	return toasts.items.map(({ message, kind }) => ({ message, kind }));
}

let host: RepositoryReadHost;

beforeEach(() => {
	_resetToasts();
	_resetHistory();
	host = RepositoryReadHost.untilTestEnds();
	host.accepts(
		"create_branch",
		"git_push",
		"redo_commit",
		"stash_pop",
		"stash_save",
	);
});

function makeRemoteState(): RemoteState {
	return createRemoteState();
}

describe("Toolbar", () => {
	it("renders Pull button", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		expect(screen.getByRole("button", { name: "Pull" })).toBeInTheDocument();
	});

	it("renders Push button", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		expect(screen.getByRole("button", { name: "Push" })).toBeInTheDocument();
	});

	it.each([
		["push", "Push", "Pull"],
		["pull", "Pull", "Push"],
		["fetch", "Pull", "Push"],
	] as const)(
		"marks the button of a running %s busy and holds the other one disabled",
		(op, busy, idle) => {
			const remoteState = makeRemoteState();
			remoteState.isRunning = true;
			remoteState.lastOp = op;

			render(Toolbar, {
				props: {
					repoPath: "/test/repo",
					remoteState,
					shownHeadOid: null,
					reviewActive: false,
				},
			});

			expect(screen.getByRole("button", { name: busy })).toHaveAttribute(
				"aria-busy",
				"true",
			);
			expect(screen.getByRole("button", { name: idle })).not.toHaveAttribute(
				"aria-busy",
			);
			expect(screen.getByRole("button", { name: idle })).toBeDisabled();
		},
	);

	it.each([
		["push", "Push", "Pushing…"],
		["pull", "Pull", "Pulling…"],
		["fetch", "Pull", "Fetching…"],
	] as const)(
		"names a running %s in its button's tooltip",
		async (op, button, tooltip) => {
			vi.useFakeTimers();
			onTestFinished(() => {
				document.querySelector(".tooltip-pop")?.remove();
				vi.useRealTimers();
			});
			const remoteState = makeRemoteState();
			remoteState.isRunning = true;
			remoteState.lastOp = op;
			render(Toolbar, {
				props: {
					repoPath: "/test/repo",
					remoteState,
					shownHeadOid: null,
					reviewActive: false,
				},
			});

			await fireEvent.mouseEnter(screen.getByRole("button", { name: button }));
			vi.advanceTimersByTime(SHOW_DELAY_MS);

			expect(document.querySelector(".tooltip-pop")).toHaveTextContent(tooltip);
		},
	);

	it("drops the busy mark once the operation ends", async () => {
		const remoteState = makeRemoteState();
		remoteState.isRunning = true;
		remoteState.lastOp = "push";
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState,
				shownHeadOid: null,
				reviewActive: false,
			},
		});

		remoteState.isRunning = false;
		await tick();

		expect(screen.getByRole("button", { name: "Push" })).not.toHaveAttribute(
			"aria-busy",
		);
	});

	it("renders Branch button", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		expect(screen.getByRole("button", { name: "Branch" })).toBeInTheDocument();
	});

	it("renders Stash and Pop buttons", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		expect(screen.getByRole("button", { name: "Stash" })).toBeInTheDocument();
		expect(screen.getByRole("button", { name: "Pop" })).toBeInTheDocument();
	});

	it("renders Undo and Redo buttons", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
		expect(screen.getByRole("button", { name: "Redo" })).toBeInTheDocument();
	});

	it("admits one undo-state read and one catch-up while repo events continue", async () => {
		const scheduler = new FakeScheduler();
		const first = host.holdNextReply("check_undo_available");

		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
			context: new Map([[SCHEDULER, scheduler]]),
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

	it("disables Redo when redo stack is empty", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});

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

		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});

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

		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});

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

		render(Toolbar, {
			props: {
				repoPath: "/another/clone",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});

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

		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});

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
		_resetToasts();
		host.refuses("redo_commit", error);
		host.seedResponse("head_oid", "abc123");
		pushRedo({
			kind: "commit",
			undoneOid: "c2",
			headOid: "abc123",
			repoPath: "/test/repo",
		});
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const redoBtn = await waitFor(() => {
			const btn = screen.getByRole("button", { name: "Redo" });
			expect(btn).toBeEnabled();
			return btn;
		});
		await fireEvent.click(redoBtn);
		await waitFor(() =>
			expect(toasted()).toContainEqual({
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
			expect(toasted()).not.toContainEqual(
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

	it("emits review-toggle on click", async () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		await fireEvent.click(reviewBtn);
		expect(host.emitted).toEqual(["review-toggle"]);
	});

	it("shows active state when reviewActive is true", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: true,
			},
		});
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn).toHaveAttribute("aria-pressed", "true");
	});

	it("shows inactive state when a diff is showing inside an active review", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: true,
				reviewPanelShowing: false,
			},
		});
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn).toHaveAttribute("aria-pressed", "false");
	});

	it("emits review-show-panel when clicked while a diff is showing in review", async () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: true,
				reviewPanelShowing: false,
			},
		});
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		await fireEvent.click(reviewBtn);
		expect(host.emitted).toEqual(["review-show-panel"]);
	});

	it("emits review-toggle when clicked while the review panel is showing", async () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: true,
				reviewPanelShowing: true,
			},
		});
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		await fireEvent.click(reviewBtn);
		expect(host.emitted).toEqual(["review-toggle"]);
	});

	it("shows the current-view count on the review filter badge", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				viewCommentCount: 3,
			},
		});
		expect(screen.getByText("3")).toBeInTheDocument();
	});

	it("hides the review filter badge when the view count is zero", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				viewCommentCount: 0,
			},
		});
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});
		expect(threadsButton.querySelector(".toolbar-badge")).toBeNull();
	});

	it("shows the review-comment count on the Review button badge", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				reviewCommentCount: 4,
			},
		});
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn.querySelector(".toolbar-badge")?.textContent).toBe("4");
	});

	it("hides the Review button badge when review-comment count is zero", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				reviewCommentCount: 0,
			},
		});
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn.querySelector(".toolbar-badge")).toBeNull();
	});

	it("renders distinct badges for the view and total counts", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				viewCommentCount: 2,
				reviewCommentCount: 4,
			},
		});
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		expect(threadsButton.querySelector(".toolbar-badge")?.textContent).toBe(
			"2",
		);
		expect(reviewBtn.querySelector(".toolbar-badge")?.textContent).toBe("4");
	});

	it("keeps badge accessible names neutral when tone is only visual priority", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				viewCommentCount: 2,
				viewCommentTone: "open",
				reviewCommentCount: 2,
				reviewCommentTone: "addressed",
			},
		});

		expect(
			screen.getByRole("img", { name: "2 review comments in this view" }),
		).toBeInTheDocument();
		expect(
			screen.getByRole("img", { name: "2 review comments in this review" }),
		).toBeInTheDocument();
	});

	it("presses the toggle on inside the group's neutral frame while threads show", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});

		expect(threadsButton.parentElement).toHaveClass("ring-border");
		expect(threadsButton.parentElement).not.toHaveClass("bg-accent-bg");
		expect(threadsButton).toHaveAttribute("aria-pressed", "true");
	});

	it("frames the toggle alone, in neutral, when review threads are hidden", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				reviewThreadsHidden: true,
			},
		});
		const threadsButton = screen.getByRole("button", {
			name: "Show review threads",
		});

		expect(threadsButton.parentElement).toHaveClass("ring-border");
		expect(threadsButton.parentElement).not.toHaveClass("bg-accent-bg");
	});

	it("presses the toggle off when review threads are hidden", () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
				reviewThreadsHidden: true,
			},
		});

		expect(
			screen.getByRole("button", { name: "Show review threads" }),
		).toHaveAttribute("aria-pressed", "false");
	});

	it.each([
		{ hidden: false, press: "Hide review threads", asks: true },
		{ hidden: true, press: "Show review threads", asks: false },
	])(
		"asks for hidden $asks when $press is pressed",
		async ({ hidden, press, asks }) => {
			const onreviewthreadshiddenchange = vi.fn();
			render(Toolbar, {
				props: {
					repoPath: "/test/repo",
					remoteState: makeRemoteState(),
					shownHeadOid: null,
					reviewActive: false,
					reviewThreadsHidden: hidden,
					onreviewthreadshiddenchange,
				},
			});

			await fireEvent.click(screen.getByRole("button", { name: press }));

			expect(onreviewthreadshiddenchange).toHaveBeenLastCalledWith(asks);
		},
	);
});

describe("Toolbar remote failure feedback", () => {
	it("records a failed push on remoteState.error without an auto-dismissing toast", async () => {
		host.refuses("git_push", { code: "non_fast_forward", message: "rejected" });
		const remoteState = makeRemoteState();

		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState,
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		await fireEvent.click(screen.getByRole("button", { name: "Push" }));

		await waitFor(() =>
			expect(remoteState.error).toEqual({
				code: "non_fast_forward",
				message: "rejected",
			}),
		);
		expect(toasted()).toEqual([]);
	});

	it("still shows a success toast on a successful push", async () => {
		const remoteState = makeRemoteState();

		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState,
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		await fireEvent.click(screen.getByRole("button", { name: "Push" }));

		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "Pushed successfully",
				kind: "success",
			}),
		);
		expect(remoteState.error).toBeNull();
	});
});

describe("Toolbar stash", () => {
	// TRUNK-231: with nothing staged the backend names staging as the next step. A bare
	// "Failed to create stash" tells the user nothing they can act on.
	it("shows the backend's stage-first message when nothing is staged", async () => {
		host.refuses("stash_save", {
			code: "nothing_to_stash",
			message: "Nothing to stash. Stage changes first.",
		});

		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		await fireEvent.click(screen.getByRole("button", { name: "Stash" }));

		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "Nothing to stash. Stage changes first.",
				kind: "error",
			}),
		);
	});

	it("stashes once when Stash is pressed twice", async () => {
		const save = host.holdNextReply("stash_save");
		onTestFinished(() => save.release(null));
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const stash = screen.getByRole("button", { name: "Stash" });

		await fireEvent.click(stash);
		await waitFor(() => expect(host.count("stash_save")).toBe(1));
		await fireEvent.click(stash);

		expect(host.count("stash_save")).toBe(1);
	});

	it("holds Stash while the repository is being stashed from elsewhere", async () => {
		const save = host.holdNextReply("stash_save");
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const stash = screen.getByRole("button", { name: "Stash" });

		const elsewhere = saveStash("/test/repo", "named");
		await tick();
		const held = stash.hasAttribute("disabled");
		save.release(null);
		await elsewhere;
		await tick();

		expect(held).toBe(true);
		expect(stash).not.toBeDisabled();
	});

	it("stashes again once the first stash settles", async () => {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const stash = screen.getByRole("button", { name: "Stash" });
		await fireEvent.click(stash);
		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "Stash created",
				kind: "success",
			}),
		);

		await fireEvent.click(stash);

		await waitFor(() => expect(host.count("stash_save")).toBe(2));
	});

	it("stashes again once a stash git refused has settled", async () => {
		host.refusesNext("stash_save", {
			code: "git_locked",
			message: "index.lock exists",
		});
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const stash = screen.getByRole("button", { name: "Stash" });
		await fireEvent.click(stash);
		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "index.lock exists",
				kind: "error",
			}),
		);

		await fireEvent.click(stash);

		await waitFor(() => expect(host.count("stash_save")).toBe(2));
	});

	it("pops one stash when Pop is pressed twice", async () => {
		host.seedResponse("list_stashes", [{ oid: "stash-0" }]);
		host.holdNextReply("stash_pop");
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const pop = screen.getByRole("button", { name: "Pop" });

		await fireEvent.click(pop);
		await waitFor(() => expect(host.count("stash_pop")).toBe(1));
		await fireEvent.click(pop);

		expect(host.count("stash_pop")).toBe(1);
	});

	it("pops again once the first pop settles", async () => {
		host.seedResponse("list_stashes", [{ oid: "stash-0" }]);
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		const pop = screen.getByRole("button", { name: "Pop" });
		await fireEvent.click(pop);
		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "Stash popped",
				kind: "success",
			}),
		);

		await fireEvent.click(pop);

		await waitFor(() => expect(host.count("stash_pop")).toBe(2));
	});

	it("shows why the stash would not apply", async () => {
		host.seedResponse("list_stashes", [{ oid: "stash-0" }]);
		host.refuses("stash_pop", {
			code: "conflict_state",
			message: "The stash conflicts with your changes.",
		});
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Pop" }));

		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "The stash conflicts with your changes.",
				kind: "error",
			}),
		);
	});
});

describe("Toolbar undo", () => {
	let view: ReturnType<typeof render<typeof Toolbar>>;

	const UNDONE = { head_oid: "parent", undone_oid: "head-commit" };

	function renderUndoable() {
		host.seedResponse("check_undo_available", true);
		host.seedResponse("head_oid", "head-commit");
		host.seedResponse("undo_commit", UNDONE);
		view = render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: "head-commit",
				reviewActive: false,
			},
		});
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
			expect(toasted()).toContainEqual(
				expect.objectContaining({ kind: "error" }),
			),
		);

		await fireEvent.click(undo);

		await waitFor(() => expect(host.count("undo_commit")).toBe(2));
		await waitFor(() =>
			expect(toasted()).not.toContainEqual(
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
			expect(toasted()).toContainEqual({ message: "not yet", kind: "error" }),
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
			expect(toasted()).toContainEqual({
				message: "HEAD has no parent",
				kind: "error",
			}),
		);
	});
});

describe("Toolbar undo and redo shortcuts", () => {
	let shown: LinearHistory;

	function linearHistory(...commits: string[]) {
		shown = new LinearHistory(host, commits);
		return shown;
	}

	function renderToolbar() {
		const view = render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: shown.tip,
				reviewActive: false,
			},
		});
		shown.repaint = (tip) => void view.rerender({ shownHeadOid: tip });
		return {
			undo: screen.getByRole("button", { name: "Undo" }),
			redo: screen.getByRole("button", { name: "Redo" }),
		};
	}

	function press(
		target: Element,
		chord: { key: string; shiftKey?: boolean; repeat?: boolean },
		modifier: "metaKey" | "ctrlKey" = "metaKey",
	) {
		return fireEvent.keyDown(target, { ...chord, [modifier]: true });
	}

	const cmdZ = { key: "z" };
	const cmdShiftZ = { key: "Z", shiftKey: true };

	it("undoes the last commit on Cmd+Z", async () => {
		const history = linearHistory("root", "parent", "tip");
		const { undo } = renderToolbar();
		await waitFor(() => expect(undo).toBeEnabled());

		const notCancelled = await press(document.body, cmdZ);

		expect(notCancelled).toBe(false);
		await waitFor(() => expect(history.tip).toBe("parent"));
	});

	it("redoes the undone commit on Cmd+Shift+Z", async () => {
		const history = linearHistory("root", "parent", "tip");
		const { undo, redo } = renderToolbar();
		await waitFor(() => expect(undo).toBeEnabled());
		await press(document.body, cmdZ);
		await waitFor(() => expect(redo).toBeEnabled());

		await press(document.body, cmdShiftZ);

		await waitFor(() => expect(history.tip).toBe("tip"));
	});

	it("undoes on Ctrl+Z outside macOS", async () => {
		const history = linearHistory("root", "parent", "tip");
		const { undo } = renderToolbar();
		await waitFor(() => expect(undo).toBeEnabled());

		await press(document.body, cmdZ, "ctrlKey");

		await waitFor(() => expect(history.tip).toBe("parent"));
	});

	it("stops offering Undo once it reaches the root commit", async () => {
		linearHistory("root", "tip");
		const { undo } = renderToolbar();
		await waitFor(() => expect(undo).toBeEnabled());

		await press(document.body, cmdZ);

		await waitFor(() => expect(undo).toBeDisabled());
	});

	it("redoes a second undone commit right after the first redo lands", async () => {
		const history = linearHistory("root", "one", "two", "three");
		const { undo, redo } = renderToolbar();
		await waitFor(() => expect(undo).toBeEnabled());
		await press(document.body, cmdZ);
		await waitFor(() => expect(history.tip).toBe("two"));
		await press(document.body, cmdZ);
		await waitFor(() => expect(history.tip).toBe("one"));
		await waitFor(() => expect(redo).toBeEnabled());
		await press(document.body, cmdShiftZ);
		await waitFor(() => expect(history.tip).toBe("two"));

		await waitFor(() => expect(redo).toBeEnabled());
		await press(document.body, cmdShiftZ);

		await waitFor(() => expect(history.tip).toBe("three"));
		expect(history.refused).toEqual([]);
	});

	describe("when on macOS", () => {
		beforeEach(() => {
			const platform = vi
				.spyOn(navigator, "platform", "get")
				.mockReturnValue("MacIntel");
			onTestFinished(() => platform.mockRestore());
		});

		it("undoes the last commit on Cmd+Z", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());

			await press(document.body, cmdZ);

			await waitFor(() => expect(history.tip).toBe("parent"));
		});

		it("leaves Ctrl+Z alone", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());

			const notCancelled = await press(document.body, cmdZ, "ctrlKey");

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});
	});

	describe("when the keys belong to something else", () => {
		it("leaves Cmd+Z to the text field that has focus", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());
			const field = document.body.appendChild(document.createElement("input"));
			onTestFinished(() => field.remove());
			field.focus();

			const notCancelled = await press(field, cmdZ);

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});

		it("leaves Cmd+Z alone while a dialog is open", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());
			const dialog = document.body.appendChild(
				document.createElement("dialog"),
			);
			onTestFinished(() => dialog.remove());
			dialog.setAttribute("open", "");

			const notCancelled = await press(document.body, cmdZ);

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});

		it("leaves Cmd+Z alone while an update freezes the app", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());
			setUpdateFrozen(true);
			onTestFinished(() => setUpdateFrozen(false));

			const notCancelled = await press(document.body, cmdZ);

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});
	});

	describe("when the history cannot take the step", () => {
		it("does nothing on Cmd+Z at the root commit", async () => {
			const history = linearHistory("root");
			renderToolbar();

			await press(document.body, cmdZ);

			expect(history.refused).toEqual([]);
		});

		it("does nothing on Cmd+Shift+Z when the redo belongs elsewhere", async () => {
			const history = linearHistory("root", "parent");
			pushRedo({
				kind: "commit",
				undoneOid: "tip",
				headOid: "other",
				repoPath: "/test/repo",
			});
			const { undo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());

			await press(document.body, cmdShiftZ);

			expect(history.refused).toEqual([]);
		});

		it("takes one step for a held Cmd+Z", async () => {
			const history = linearHistory("root", "one", "two");
			const { undo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());
			await press(document.body, cmdZ);
			await waitFor(() => expect(history.tip).toBe("one"));
			await waitFor(() => expect(undo).toBeEnabled());

			const notCancelled = await press(document.body, {
				...cmdZ,
				repeat: true,
			});

			expect(notCancelled).toBe(false);
			expect(history.tip).toBe("one");
		});

		it("ignores Cmd+Shift+Z while an undo is still running", async () => {
			const history = linearHistory("root", "one", "two");
			const { undo, redo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());
			await press(document.body, cmdZ);
			await waitFor(() => expect(redo).toBeEnabled());
			const release = history.hold();
			await press(document.body, cmdZ);

			await press(document.body, cmdShiftZ);
			release();

			await waitFor(() => expect(history.tip).toBe("root"));
			await waitFor(() => expect(redo).toBeEnabled());
			expect(history.refused).toEqual([]);
		});

		it("ignores Cmd+Z while a redo is still running", async () => {
			const history = linearHistory("root", "one", "two");
			const { undo, redo } = renderToolbar();
			await waitFor(() => expect(undo).toBeEnabled());
			await press(document.body, cmdZ);
			await waitFor(() => expect(redo).toBeEnabled());
			const release = history.hold();
			await press(document.body, cmdShiftZ);

			await press(document.body, cmdZ);
			release();

			await waitFor(() => expect(history.tip).toBe("two"));
			expect(history.refused).toEqual([]);
		});
	});
});

describe("Toolbar branch creation", () => {
	async function createBranch(name: string) {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: null,
				reviewActive: false,
			},
		});
		await fireEvent.click(screen.getByRole("button", { name: "Branch" }));
		await fireEvent.input(screen.getByLabelText(/Branch name/), {
			target: { value: name },
		});
		await fireEvent.click(
			screen.getByRole("button", { name: "Create branch" }),
		);
	}

	it("toasts the checkout of the new branch", async () => {
		await createBranch("feature");

		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "Checked out feature",
				kind: "success",
			}),
		);
	});

	// TRUNK-277: a refused creation writes nothing, so a success toast would be a lie.
	it("shows the conflict message when uncommitted changes conflict", async () => {
		host.refuses("create_branch", {
			code: "dirty_workdir",
			message: "conflict",
		});

		await createBranch("feature");

		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: CHECKOUT_CONFLICT_MESSAGE,
				kind: "error",
			}),
		);
	});

	it("names the branch that already holds the name", async () => {
		const message =
			"A branch named 'feat' already exists, so 'feat/x' cannot be created";
		host.refuses("create_branch", { code: "branch_exists", message });

		await createBranch("feat/x");

		await waitFor(() =>
			expect(toasted()).toContainEqual({ message: message, kind: "error" }),
		);
	});
});

describe("Toolbar undo of a branch delete", () => {
	const TOPIC: DeletedBranch = {
		deletion: 7,
		name: "topic",
		tip: "5f3c2a1b9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b",
		head_oid: "head-commit",
	};
	const DELETED_AGAIN: DeletedBranch = { ...TOPIC, deletion: 8 };

	function backend({
		commitUndoable = true,
		head = "head-commit" as string | null,
	} = {}) {
		host.seedResponse("check_undo_available", commitUndoable);
		host.seedResponse("head_oid", head);
		host.accepts("restore_branch");
		host.seedResponse("redo_branch_delete", DELETED_AGAIN);
		host.seedResponse("undo_commit", {
			head_oid: "parent",
			undone_oid: "head-commit",
		});
	}

	async function renderToolbar() {
		render(Toolbar, {
			props: {
				repoPath: "/test/repo",
				remoteState: makeRemoteState(),
				shownHeadOid: "head-commit",
				reviewActive: false,
			},
		});
		const undo = screen.getByRole("button", { name: "Undo" });
		await waitFor(() => expect(undo).toBeEnabled());
		return { undo, redo: screen.getByRole("button", { name: "Redo" }) };
	}

	async function undoThenRedo() {
		recordDeletion("/test/repo", TOPIC);
		backend();
		const { undo, redo } = await renderToolbar();
		await fireEvent.click(undo);
		await waitFor(() => expect(redo).toBeEnabled());
		await fireEvent.click(redo);
		return { undo, redo };
	}

	function tooltipOn(button: HTMLElement): string | null {
		vi.useFakeTimers();
		onTestFinished(() => {
			document.querySelector(".tooltip-pop")?.remove();
			vi.useRealTimers();
		});
		button.dispatchEvent(new MouseEvent("mouseenter"));
		vi.advanceTimersByTime(SHOW_DELAY_MS);
		return document.querySelector(".tooltip-pop")?.textContent ?? null;
	}

	it("puts a deleted branch back on Undo while HEAD has not moved since", async () => {
		recordDeletion("/test/repo", TOPIC);
		backend();
		const { undo } = await renderToolbar();

		await fireEvent.click(undo);

		await waitFor(() =>
			expect(toasted()).toContainEqual({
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
		backend();
		const { undo } = await renderToolbar();

		await fireEvent.click(undo);

		await waitFor(() => expect(host.sent("undo_commit")).toHaveLength(1));
		expect(host.sent("restore_branch")).toEqual([]);
	});

	it("takes back a commit that landed after the toolbar last looked", async () => {
		recordDeletion("/test/repo", TOPIC);
		backend();
		const { undo } = await renderToolbar();
		backend({ head: "a-commit-just-made" });

		await fireEvent.click(undo);

		await waitFor(() => expect(host.sent("undo_commit")).toHaveLength(1));
		expect(host.sent("restore_branch")).toEqual([]);
	});

	it("puts the branch back once what moved HEAD since cannot be undone", async () => {
		recordDeletion("/test/repo", { ...TOPIC, head_oid: "before-the-pull" });
		backend({ commitUndoable: false });
		const { undo } = await renderToolbar();

		await fireEvent.click(undo);

		await waitFor(() => expect(host.sent("restore_branch")).toHaveLength(1));
	});

	it("puts back a branch deleted while HEAD had no commit, and offers to delete it again", async () => {
		recordDeletion("/test/repo", { ...TOPIC, head_oid: null });
		backend({ commitUndoable: false, head: null });
		const { undo, redo } = await renderToolbar();

		await fireEvent.click(undo);

		await waitFor(() => expect(redo).toBeEnabled());
		expect(host.sent("restore_branch")).toEqual([
			{ path: "/test/repo", deletion: 7, seenHeadOid: null },
		]);
	});

	it("names the branch Undo will put back", async () => {
		recordDeletion("/test/repo", TOPIC);
		backend();
		const { undo } = await renderToolbar();

		expect(tooltipOn(undo)).toBe("Undo delete of branch topic");
	});

	it("names the branch Redo will delete again", async () => {
		recordDeletion("/test/repo", TOPIC);
		backend();
		const { undo, redo } = await renderToolbar();
		await fireEvent.click(undo);
		await waitFor(() => expect(redo).toBeEnabled());

		expect(tooltipOn(redo)).toBe("Redo delete of branch topic");
	});

	it("puts the branch back once when Undo is pressed twice", async () => {
		recordDeletion("/test/repo", TOPIC);
		backend();
		const restore = host.holdNextReply("restore_branch");
		const { undo } = await renderToolbar();

		await fireEvent.click(undo);
		await fireEvent.click(undo);
		restore.release(null);

		await waitFor(() => expect(undo).toBeEnabled());
		expect(host.sent("restore_branch")).toHaveLength(1);
		expect(host.sent("undo_commit")).toEqual([]);
	});

	it("deletes the branch again on Redo", async () => {
		await undoThenRedo();

		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "Deleted branch topic (was 5f3c2a1)",
				kind: "success",
			}),
		);
		expect(host.sent("redo_branch_delete")).toEqual([
			{ path: "/test/repo", branchName: "topic", expectedTip: TOPIC.tip },
		]);
	});

	it("offers the delete Redo made to Undo", async () => {
		await undoThenRedo();

		await waitFor(() =>
			expect(lastDeletion("/test/repo")).toEqual(DELETED_AGAIN),
		);
	});

	it("keeps the delete for another try when HEAD moved as Undo was pressed", async () => {
		const message =
			"HEAD has moved since Undo was pressed, so nothing was undone";
		recordDeletion("/test/repo", TOPIC);
		backend();
		host.refuses("restore_branch", { code: "undo_stale", message });
		const { undo } = await renderToolbar();

		await fireEvent.click(undo);

		await waitFor(() =>
			expect(toasted()).toContainEqual({ message, kind: "error" }),
		);
		expect(lastDeletion("/test/repo")).toEqual(TOPIC);
	});

	it("keeps the delete for another try when the restore fails otherwise", async () => {
		recordDeletion("/test/repo", TOPIC);
		backend();
		host.refuses("restore_branch", {
			code: "git_locked",
			message: "config is locked",
		});
		const { undo } = await renderToolbar();

		await fireEvent.click(undo);

		await waitFor(() =>
			expect(toasted()).toContainEqual({
				message: "config is locked",
				kind: "error",
			}),
		);
		expect(lastDeletion("/test/repo")).toEqual(TOPIC);
	});

	it.each<[string, TrunkError["code"]]>([
		["a branch made since has taken its name", "branch_exists"],
		["the repository no longer has its commit", "restore_missing"],
	])("drops a delete once %s", async (_, code) => {
		const message = `refused with ${code}`;
		recordDeletion("/test/repo", TOPIC);
		backend();
		host.refuses("restore_branch", { code, message });
		const { undo } = await renderToolbar();

		await fireEvent.click(undo);

		await waitFor(() =>
			expect(toasted()).toContainEqual({ message, kind: "error" }),
		);
		expect(lastDeletion("/test/repo")).toBeNull();
	});

	it.each<[string, TrunkError["code"]]>([
		["the branch is already gone", "redo_missing"],
		["the branch has moved since the undo", "redo_stale"],
		["the branch is checked out here", "cannot_delete_head"],
		["a worktree uses the branch", "worktree_changed"],
	])("drops a redo once %s", async (_, code) => {
		const message = `refused with ${code}`;

		host.refusesNext("redo_branch_delete", { code, message });

		await undoThenRedo();

		await waitFor(() =>
			expect(toasted()).toContainEqual({ message, kind: "error" }),
		);
		expect(pendingRedo("/test/repo")).toBeNull();
	});

	it("keeps a redo the backend could not finish for another try", async () => {
		const message = "config is locked";
		host.refusesNext("redo_branch_delete", { code: "git_locked", message });

		const { redo } = await undoThenRedo();

		await waitFor(() =>
			expect(toasted()).toContainEqual({ message, kind: "error" }),
		);
		expect(redo).toBeEnabled();
	});
});
