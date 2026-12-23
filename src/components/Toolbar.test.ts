import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { type ComponentProps, tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../__tests__/helpers/shown-toasts.js";
import { CHECKOUT_CONFLICT_MESSAGE } from "../lib/checkout.js";
import { createRemoteState } from "../lib/remote-state.svelte.js";
import { saveStash } from "../lib/stash-actions.js";
import { _resetToasts } from "../lib/toast.svelte.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";
import Toolbar from "./Toolbar.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	_resetToasts();
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("create_branch", "git_push", "stash_pop", "stash_save");
});

/** Shows the toolbar of a repository with no operation running, save what a test
 *  names. */
function showToolbar(overrides: Partial<ComponentProps<typeof Toolbar>> = {}) {
	render(Toolbar, {
		props: {
			repoPath: "/test/repo",
			remoteState: createRemoteState(),
			shownHeadOid: null,
			reviewActive: false,
			...overrides,
		},
	});
}

describe("Toolbar", () => {
	it("renders Pull button", () => {
		showToolbar();
		expect(screen.getByRole("button", { name: "Pull" })).toBeInTheDocument();
	});

	it("renders Push button", () => {
		showToolbar();
		expect(screen.getByRole("button", { name: "Push" })).toBeInTheDocument();
	});

	it.each([
		["push", "Push", "Pull"],
		["pull", "Pull", "Push"],
		["fetch", "Pull", "Push"],
	] as const)(
		"marks the button of a running %s busy and holds the other one disabled",
		(op, busy, idle) => {
			const remoteState = createRemoteState();
			remoteState.isRunning = true;
			remoteState.lastOp = op;

			showToolbar({ remoteState });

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
			const remoteState = createRemoteState();
			remoteState.isRunning = true;
			remoteState.lastOp = op;
			showToolbar({ remoteState });

			await fireEvent.mouseEnter(screen.getByRole("button", { name: button }));
			vi.advanceTimersByTime(SHOW_DELAY_MS);

			expect(document.querySelector(".tooltip-pop")).toHaveTextContent(tooltip);
		},
	);

	it("drops the busy mark once the operation ends", async () => {
		const remoteState = createRemoteState();
		remoteState.isRunning = true;
		remoteState.lastOp = "push";
		showToolbar({ remoteState });

		remoteState.isRunning = false;
		await tick();

		expect(screen.getByRole("button", { name: "Push" })).not.toHaveAttribute(
			"aria-busy",
		);
	});

	it("renders Branch button", () => {
		showToolbar();
		expect(screen.getByRole("button", { name: "Branch" })).toBeInTheDocument();
	});

	it("renders Undo and Redo buttons", () => {
		showToolbar();

		expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
		expect(screen.getByRole("button", { name: "Redo" })).toBeInTheDocument();
	});

	it("renders Stash and Pop buttons", () => {
		showToolbar();
		expect(screen.getByRole("button", { name: "Stash" })).toBeInTheDocument();
		expect(screen.getByRole("button", { name: "Pop" })).toBeInTheDocument();
	});
});

describe("Toolbar remote failure feedback", () => {
	it("records a failed push on remoteState.error without an auto-dismissing toast", async () => {
		host.refuses("git_push", { code: "non_fast_forward", message: "rejected" });
		const remoteState = createRemoteState();

		showToolbar({ remoteState });
		await fireEvent.click(screen.getByRole("button", { name: "Push" }));

		await waitFor(() =>
			expect(remoteState.error).toEqual({
				code: "non_fast_forward",
				message: "rejected",
			}),
		);
		expect(toastsShown()).toEqual([]);
	});

	it("still shows a success toast on a successful push", async () => {
		const remoteState = createRemoteState();

		showToolbar({ remoteState });
		await fireEvent.click(screen.getByRole("button", { name: "Push" }));

		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "Pushed successfully",
				kind: "success",
			}),
		);
		expect(remoteState.error).toBeNull();
	});
});

describe("Toolbar stash", () => {
	// With nothing staged the backend names staging as the next step. A bare
	// "Failed to create stash" tells the user nothing they can act on.
	it("shows the backend's stage-first message when nothing is staged", async () => {
		host.refuses("stash_save", {
			code: "nothing_to_stash",
			message: "Nothing to stash. Stage changes first.",
		});

		showToolbar();
		await fireEvent.click(screen.getByRole("button", { name: "Stash" }));

		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "Nothing to stash. Stage changes first.",
				kind: "error",
			}),
		);
	});

	it("stashes once when Stash is pressed twice", async () => {
		const save = host.holdNextReply("stash_save");
		onTestFinished(() => save.release(null));
		showToolbar();
		const stash = screen.getByRole("button", { name: "Stash" });

		await fireEvent.click(stash);
		await waitFor(() => expect(host.count("stash_save")).toBe(1));
		await fireEvent.click(stash);

		expect(host.count("stash_save")).toBe(1);
	});

	it("holds Stash while the repository is being stashed from elsewhere", async () => {
		const save = host.holdNextReply("stash_save");
		showToolbar();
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
		showToolbar();
		const stash = screen.getByRole("button", { name: "Stash" });
		await fireEvent.click(stash);
		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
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
		showToolbar();
		const stash = screen.getByRole("button", { name: "Stash" });
		await fireEvent.click(stash);
		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "index.lock exists",
				kind: "error",
			}),
		);

		await fireEvent.click(stash);

		await waitFor(() => expect(host.count("stash_save")).toBe(2));
	});

	it("pops one stash when Pop is pressed twice", async () => {
		host.seedResponse("list_stashes", [{ oid: "stash-0" }]);
		const held = host.holdNextReply("stash_pop");
		onTestFinished(() => held.release(null));
		showToolbar();
		const pop = screen.getByRole("button", { name: "Pop" });

		await fireEvent.click(pop);
		await waitFor(() => expect(host.count("stash_pop")).toBe(1));
		await fireEvent.click(pop);

		expect(host.count("stash_pop")).toBe(1);
	});

	it("pops again once the first pop settles", async () => {
		host.seedResponse("list_stashes", [{ oid: "stash-0" }]);
		showToolbar();
		const pop = screen.getByRole("button", { name: "Pop" });
		await fireEvent.click(pop);
		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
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
		showToolbar();

		await fireEvent.click(screen.getByRole("button", { name: "Pop" }));

		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "The stash conflicts with your changes.",
				kind: "error",
			}),
		);
	});
});

describe("Toolbar branch creation", () => {
	async function createBranch(name: string) {
		showToolbar();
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
			expect(toastsShown()).toContainEqual({
				message: "Checked out feature",
				kind: "success",
			}),
		);
	});

	// A refused creation writes nothing, so a success toast would be a lie.
	it("shows the conflict message when uncommitted changes conflict", async () => {
		host.refuses("create_branch", {
			code: "dirty_workdir",
			message: "conflict",
		});

		await createBranch("feature");

		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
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
			expect(toastsShown()).toContainEqual({ message: message, kind: "error" }),
		);
	});
});
