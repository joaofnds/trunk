import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { makeStash } from "../../__tests__/helpers/factories.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { LANDED } from "../../__tests__/helpers/outcomes.js";
import {
	aFailureOf,
	idleRemote,
	keepRunning,
	remoteRunning,
} from "../../__tests__/helpers/remote-state.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { aTabState } from "../../__tests__/helpers/tab-state.js";
import { CHECKOUT_CONFLICT_MESSAGE } from "../../lib/refs/checkout.js";
import { WindowReview } from "../../lib/review/window-review.svelte.js";
import { saveStash } from "../../lib/staging/stash-actions.js";
import Toolbar from "./Toolbar.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("create_branch", "git_push", "stash_save");
	host.seedResponse("stash_pop", LANDED);
});

function showToolbar(remoteState = idleRemote()) {
	render(Toolbar, {
		props: {
			repoPath: "/test/repo",
			tab: aTabState(remoteState),
			review: new WindowReview(),
		},
		context: clockContext(),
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
			showToolbar(remoteRunning(op));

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
			showToolbar(remoteRunning(op));

			const trigger = screen.getByRole("button", { name: button });
			expect(tooltipOver(trigger)).toBe(tooltip);
		},
	);

	it("drops the busy mark once the operation ends", async () => {
		const remoteState = idleRemote();
		const end = keepRunning(remoteState, "push");
		showToolbar(remoteState);

		await end();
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
	it("records a failed push without an auto-dismissing toast", async () => {
		host.refuses("git_push", { code: "non_fast_forward", message: "rejected" });
		const remoteState = idleRemote();

		showToolbar(remoteState);
		await fireEvent.click(screen.getByRole("button", { name: "Push" }));

		await waitFor(() =>
			expect(remoteState.notice).toEqual(
				aFailureOf("push", {
					code: "non_fast_forward",
					message: "rejected",
				}),
			),
		);
		expect(toastsShown()).toEqual([]);
	});

	it("still shows a success toast on a successful push", async () => {
		const remoteState = idleRemote();

		showToolbar(remoteState);
		await fireEvent.click(screen.getByRole("button", { name: "Push" }));

		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "Pushed successfully",
				kind: "success",
			}),
		);
		expect(remoteState.notice).toBeNull();
	});
});

describe("Toolbar stash", () => {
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
		onTestFinished(() => save.release());
		showToolbar();
		const stash = screen.getByRole("button", { name: "Stash" });

		await fireEvent.click(stash);
		await waitFor(() => expect(host.count("stash_save")).toBe(1));
		await fireEvent.click(stash);

		expect(host.count("stash_save")).toBe(1);
	});

	it("shows Stash running while the repository is stashed from elsewhere", async () => {
		const save = host.holdNextReply("stash_save");
		showToolbar();
		const stash = screen.getByRole("button", { name: "Stash" });

		const elsewhere = saveStash("/test/repo", { message: "named" });
		await tick();
		const running = stash.getAttribute("aria-busy");
		save.release();
		await elsewhere;
		await tick();

		expect(running).toBe("true");
		expect(stash).not.toHaveAttribute("aria-busy");
	});

	it("shows Pop running until its stash is popped", async () => {
		host.seedResponse("list_stashes", [makeStash(0)]);
		const reply = host.holdNextReply("stash_pop");
		showToolbar();
		const pop = screen.getByRole("button", { name: "Pop" });

		await fireEvent.click(pop);
		const running = pop.getAttribute("aria-busy");
		reply.release(LANDED);

		expect(running).toBe("true");
		await waitFor(() => expect(pop).not.toHaveAttribute("aria-busy"));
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
		host.seedResponse("list_stashes", [makeStash(0)]);
		const held = host.holdNextReply("stash_pop");
		onTestFinished(() => held.release(LANDED));
		showToolbar();
		const pop = screen.getByRole("button", { name: "Pop" });

		await fireEvent.click(pop);
		await waitFor(() => expect(host.count("stash_pop")).toBe(1));
		await fireEvent.click(pop);

		expect(host.count("stash_pop")).toBe(1);
	});

	it("pops again once the first pop settles", async () => {
		host.seedResponse("list_stashes", [makeStash(0)]);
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
		host.seedResponse("list_stashes", [makeStash(0)]);
		host.refuses("stash_pop", {
			code: "stash_not_found",
			message: "The stash is gone.",
		});
		showToolbar();

		await fireEvent.click(screen.getByRole("button", { name: "Pop" }));

		await waitFor(() =>
			expect(toastsShown()).toContainEqual({
				message: "The stash is gone.",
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
