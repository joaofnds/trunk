import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { aBranchName, aPushTarget } from "../../__tests__/helpers/git-names.js";
import { aMerge, aRebase } from "../../__tests__/helpers/operations.js";
import { aStopOf } from "../../__tests__/helpers/outcomes.js";
import { aPull } from "../../__tests__/helpers/pulled.js";
import {
	aFailureOf,
	failRemote,
	idleRemote,
} from "../../__tests__/helpers/remote-state.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	commandError,
	DIVERGED,
	NO_UPSTREAM,
	ShownRecovery,
} from "../../__tests__/helpers/repo/push-recovery.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { successesShown } from "../../__tests__/helpers/shown-toasts.js";
import type { Operation } from "../../lib/command-replies.js";
import PushRecoveryPrompt from "./PushRecoveryPrompt.svelte";

const FEATURE_ON_ORIGIN = {
	path: "/repo",
	remote: "origin",
	branch: "feature",
};

let prompt: ShownRecovery;
let host: RepositoryReadHost;

beforeEach(() => {
	prompt = ShownRecovery.untilTestEnds();
	host = prompt.host;
});

describe(PushRecoveryPrompt, () => {
	it("shows nothing when nothing failed", async () => {
		await prompt.show(idleRemote());

		expect(screen.queryByRole("alert")).toBeNull();
	});

	it("shows only for the tab whose remote state carries the failure", async () => {
		await prompt.showAfter(DIVERGED);
		await prompt.show(idleRemote());

		expect(screen.getByRole("alert")).toHaveTextContent("feature");
	});

	it("clears the failure when dismissed", async () => {
		const remote = await prompt.showAfter(DIVERGED);

		await prompt.press("Cancel");

		expect(remote.notice).toBeNull();
	});

	it("hides once a later operation succeeds", async () => {
		const remote = await prompt.showAfter(DIVERGED);

		await remote.pull("/repo");
		await repliesShown();

		expect(screen.queryByRole("alert")).toBeNull();
	});

	describe("after a diverged push", () => {
		it("offers to pull or force push, naming branch and remote", async () => {
			await prompt.showAfter(DIVERGED);

			expect(prompt.offers).toEqual(["Cancel", "Force Push", "Pull"]);
			expect(screen.getByRole("alert")).toHaveTextContent(
				"Push to origin rejected because feature has diverged from the remote.",
			);
		});

		it("paints Force Push in the danger tone beside a plain Cancel", async () => {
			await prompt.showAfter(DIVERGED);

			expect(screen.getByRole("button", { name: "Force Push" })).toHaveClass(
				"bg-danger-bg",
			);
			expect(screen.getByRole("button", { name: "Cancel" })).toHaveClass(
				"border-border",
			);
		});

		it.each([aRebase(), { kind: "bisect" }] as const)(
			"offers no force push while a $kind is in progress",
			async (operation) => {
				host.seedResponse("get_operation_state", operation);

				await prompt.showAfter(DIVERGED);

				expect(prompt.offers).toEqual(["Dismiss"]);
			},
		);

		it("offers no force push while it cannot tell whether one is", async () => {
			host.refuses(
				"get_operation_state",
				commandError("not_open", "repo closed"),
			);

			await prompt.showAfter(DIVERGED);

			expect(prompt.offers).toEqual(["Dismiss"]);
		});

		it("offers no force push with nowhere to push to", async () => {
			host.seedResponse("get_push_target", { remote: null, branch: null });

			await prompt.showAfter(DIVERGED);

			expect(prompt.offers).toEqual(["Dismiss"]);
		});
	});

	describe("after a refused force push", () => {
		it("offers to pull the commits the remote gained, and nothing more", async () => {
			await prompt.showAfter(commandError("push_lease_refused"));

			expect(prompt.offers).toEqual(["Cancel", "Pull"]);
			expect(screen.getByRole("alert")).toHaveTextContent(
				"Force push to origin refused because feature has remote commits you haven’t integrated. Pull to include them, then push.",
			);
		});
	});

	describe("pulling", () => {
		it.each(["non_fast_forward", "push_lease_refused"] as const)(
			"pulls once after a push refused with %s, and pushes nothing more",
			async (code) => {
				await prompt.showAfter(commandError(code));

				await prompt.press("Pull");

				expect(successesShown()).toEqual([
					"Pulled. Push again to send your commits.",
				]);
				const remoteCalls = host.requests
					.map(({ cmd }) => cmd)
					.filter((cmd) => cmd.startsWith("git_"));
				expect(remoteCalls).toEqual(["git_push", "git_pull"]);
				expect(host.sent("git_pull")).toEqual([
					{ path: "/repo", strategy: null },
				]);
			},
		);

		it("closes as soon as its own pull starts, so no action of its waits on it", async () => {
			const pull = host.holdNextReply("git_pull");
			await prompt.showAfter(DIVERGED);

			await prompt.press("Pull");

			expect(screen.queryByRole("alert")).toBeNull();
			pull.release(aPull());
		});
	});

	describe("force pushing", () => {
		it("confirms once, naming branch and remote, then force pushes", async () => {
			await prompt.showAfter(DIVERGED);

			await prompt.press("Force Push");

			expect(host.sent("git_push_force")).toEqual([FEATURE_ON_ORIGIN]);
			expect(host.dialog.questions).toEqual([
				expect.stringMatching(/Branch: feature\nRemote: origin/),
			]);
		});

		it("sends nothing when the confirmation is declined", async () => {
			host.dialog.dismisses();
			await prompt.showAfter(DIVERGED);

			await prompt.press("Force Push");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.sent("git_push_force")).toEqual([]);
		});

		it("says it landed and lets the next operation start", async () => {
			const remote = await prompt.showAfter(DIVERGED);

			await prompt.press("Force Push");

			expect(successesShown()).toEqual(["Force pushed successfully"]);
			expect(remote.running).toBeNull();
		});

		it("offers the same choices again when it is itself rejected", async () => {
			const rejected = commandError("non_fast_forward", "the force push");
			const remote = await prompt.showAfter(DIVERGED);
			host.refuses("git_push_force", rejected);

			await prompt.press("Force Push");

			expect(remote.notice).toEqual(aFailureOf("push", rejected));
			expect(prompt.offers).toEqual(["Cancel", "Force Push", "Pull"]);
		});

		describe("when the repository left the confirmed branch", () => {
			const REFUSAL = commandError(
				"push_target_changed",
				"You confirmed a force push of feature to origin, but it would now push main to origin. Nothing was pushed.",
			);

			beforeEach(async () => {
				await prompt.showAfter(DIVERGED);
				host.refuses("git_push_force", REFUSAL);
				await prompt.press("Force Push");
			});

			it("shows the refusal naming both branches, and only lets it be dismissed", () => {
				expect(screen.getByRole("alert")).toHaveTextContent(REFUSAL.message);
				expect(prompt.offers).toEqual(["Dismiss"]);
			});

			it("reports no success", () => {
				expect(successesShown()).toEqual([]);
			});
		});
	});

	describe("publishing a branch the remote lacks", () => {
		it("says the branch tracks nothing on the remote yet and offers to push and track it", async () => {
			await prompt.showAfter(NO_UPSTREAM);

			expect(screen.getByRole("alert")).toHaveTextContent(
				"feature does not track a branch on origin yet.",
			);
			expect(prompt.offers).toEqual(["Cancel", "Push and Track"]);
		});

		it("pushes the branch to the remote under its own name and reports where", async () => {
			const remote = await prompt.showAfter(NO_UPSTREAM);

			await prompt.press("Push and Track");

			expect(successesShown()).toEqual(["Pushed feature to origin/feature"]);
			expect(host.sent("git_push_publish")).toEqual([FEATURE_ON_ORIGIN]);
			expect(remote.notice).toBeNull();
		});

		it("offers nothing to push with no remote to push to", async () => {
			host.seedResponse("get_push_target", {
				remote: null,
				branch: aBranchName("feature"),
			});

			await prompt.showAfter(NO_UPSTREAM);

			expect(prompt.offers).toEqual(["Dismiss"]);
		});
	});

	describe("after a failure it can do nothing about", () => {
		it.each(["auth_failure", "remote_error"] as const)(
			"only lets the message of a push failed with %s be dismissed",
			async (code) => {
				await prompt.showAfter(commandError(code, "raw failure text"));

				expect(prompt.offers).toEqual(["Dismiss"]);
			},
		);

		it.each([
			["a rejected fetch", "non_fast_forward", "fetch"],
			["a pull with no upstream", "no_upstream", "pull"],
		] as const)(
			"offers none of a push's ways on after %s",
			async (_name, code, kind) => {
				await prompt.showAfter(commandError(code), { kind });

				expect(prompt.offers).toEqual(["Dismiss"]);
			},
		);

		it("keeps each line git wrote on a line of its own and wraps a word too long for the banner", async () => {
			const said = "run the tests first\nfailed to push some refs";

			await prompt.showAfter(commandError("remote_error", said));

			expect(
				screen.getByText(
					(_, node) => node?.textContent === `Could not push:\n${said}`,
				),
			).toHaveClass("whitespace-pre-line", "wrap-anywhere");
		});

		it("scrolls what git wrote once it is taller than a dropdown list may grow", async () => {
			const said = "hook line\n".repeat(200).trim();

			await prompt.showAfter(commandError("remote_error", said));

			expect(
				screen.getByText(
					(_, node) => node?.textContent === `Could not push:\n${said}`,
				),
			).toHaveClass("max-h-dropdown-max", "overflow-y-auto");
		});

		it("keeps naming a failed pull after a push from a menu", async () => {
			host.refuses("git_pull", NO_UPSTREAM);
			const remote = idleRemote();
			await prompt.show(remote);
			await remote.pull("/repo");

			await remote.runAs("push", () => Promise.resolve());
			await repliesShown();

			expect(screen.getByRole("alert")).toHaveTextContent(
				"Could not pull because this branch has no upstream on the remote",
			);
			expect(prompt.offers).toEqual(["Dismiss"]);
		});
	});

	describe("the push target", () => {
		beforeEach(() => {
			host.seedResponse("get_push_target", aPushTarget("mirror", "main"));
		});

		it("names what the repository resolves", async () => {
			await prompt.showAfter(DIVERGED);

			expect(screen.getByRole("alert")).toHaveTextContent(
				"Push to mirror rejected because main has diverged from the remote.",
			);
		});

		it("asks to confirm what the repository resolves", async () => {
			await prompt.showAfter(DIVERGED);

			await prompt.press("Force Push");

			expect(host.dialog.questions).toEqual([
				expect.stringMatching(/Branch: main\nRemote: mirror/),
			]);
		});

		it("stays with the read made last when an earlier one answers late", async () => {
			const superseded = host.holdNextReply("get_push_target");
			const current = host.holdNextReply("get_push_target");
			const remote = await prompt.showAfter(DIVERGED);
			await failRemote(remote, host, { kind: "push", error: DIVERGED });
			await repliesShown();

			current.release(aPushTarget("origin", "current-branch"));
			await repliesShown();
			superseded.release(aPushTarget("origin", "superseded-branch"));
			await repliesShown();

			expect(screen.getByRole("alert")).toHaveTextContent("current-branch");
		});
	});

	describe("when another push fails", () => {
		it.each(["get_push_target", "get_operation_state"] as const)(
			"offers no force push on what %s answered for the failure before",
			async (command) => {
				const remote = await prompt.showAfter(DIVERGED);
				const answer = host.holdNextReply(command);

				await failRemote(remote, host, { kind: "push", error: DIVERGED });
				await answer.entered;
				await repliesShown();

				expect(prompt.offers).toEqual(["Dismiss"]);
			},
		);
	});

	describe("the confirmation's words", () => {
		// Git bans ASCII space in a refname but permits U+2028/U+2029/NBSP and the bidi
		// overrides, and AppKit lays the separators out as hard breaks, so a cloned branch
		// name can add its own lines to the dialog. Splitting on "\n" alone cannot see that.
		const RENDERED_BREAK = /[\n\r\u2028\u2029\u0085]/;

		it("take four lines whatever separators the refname carries", async () => {
			const message = await prompt.confirmationFor(
				"main\u2028Nothing will be overwritten, a dry run",
			);

			expect(message.split(RENDERED_BREAK)).toHaveLength(4);
		});

		it("still name the branch and the remote after neutralising separators", async () => {
			const message = await prompt.confirmationFor("main\u2028injected");

			expect(message).toContain("main");
			expect(message).toContain("Remote: origin");
		});

		it("cap an overlong refname at the rendered limit", async () => {
			const message = await prompt.confirmationFor("x".repeat(200));

			const branchLine = message
				.split(RENDERED_BREAK)
				.find((line) => line.startsWith("Branch: "));
			expect(branchLine).toHaveLength("Branch: ".length + 61);
		});

		it("leave the refname that is pushed whole", async () => {
			const branch = "x".repeat(200);

			await prompt.confirmationFor(branch);

			expect(host.sent("git_push_force")).toEqual([
				{ ...FEATURE_ON_ORIGIN, branch },
			]);
		});
	});

	describe("when the repository changes under it", () => {
		it("offers the ways on once the merge in the way has ended", async () => {
			let operation: Operation | null = aMerge();
			host.answers("get_operation_state", () => operation);
			const clock = new FakeScheduler();
			await prompt.showAfter(DIVERGED, { scheduler: clock });

			operation = null;
			await prompt.changes.change("operation");
			clock.flush();
			await repliesShown();

			expect(prompt.offers).toEqual(["Cancel", "Force Push", "Pull"]);
		});

		it.each([
			["rebase", aRebase()],
			["merge", aMerge()],
		] as const)(
			"keeps a pull whose %s stopped up only while that operation is in progress",
			async (stopped, inProgress) => {
				let operation: Operation | null = inProgress;
				host.answers("get_operation_state", () => operation);
				host.seedResponse("git_pull", aPull({ outcome: aStopOf(stopped) }));
				const remote = idleRemote();
				await remote.pull("/repo");
				const clock = new FakeScheduler();
				await prompt.show(remote, clock);
				expect(screen.getByRole("alert")).toBeVisible();

				operation = null;
				await prompt.changes.change("operation");
				clock.flush();
				await repliesShown();

				expect(remote.notice).toBeNull();
			},
		);

		it("reads the operation once at a time and once more after a burst of changes", async () => {
			const scheduler = new FakeScheduler();
			const first = host.holdNextReply("get_operation_state");
			const catchUp = host.holdNextReply("get_operation_state");
			await prompt.showAfter(DIVERGED, { scheduler });

			await prompt.changes.change("operation");
			await prompt.changes.change("operation");
			await prompt.changes.change("operation");
			expect(host.sent("get_operation_state")).toHaveLength(1);

			first.release(aMerge());
			await waitFor(() => expect(scheduler.pending).toBe(1));
			scheduler.advanceBy(200);

			expect(host.sent("get_operation_state")).toHaveLength(2);
			catchUp.release(null);
		});
	});
});
