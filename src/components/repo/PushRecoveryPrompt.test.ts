import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { mount, tick, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { aBranchName, aPushTarget } from "../../__tests__/helpers/git-names.js";
import { reactiveProps } from "../../__tests__/helpers/reactive-props.svelte.js";
import {
	failRemote,
	idleRemote,
} from "../../__tests__/helpers/remote-state.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { OperationInfo } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import type { RemoteOpKind } from "../../lib/remote/remote-error.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import { toasts } from "../../lib/toast.svelte.js";
import PushRecoveryPrompt from "./PushRecoveryPrompt.svelte";

let host: RepositoryReadHost;

const NONE_OP: OperationInfo = {
	op_type: "None",
	source_branch: null,
	target_branch: null,
	onto_oid: null,
	progress: null,
	rebase_message: null,
	commit: null,
};

const REBASE_OP: OperationInfo = { ...NONE_OP, op_type: "Rebase" };
const MERGE_OP: OperationInfo = { ...NONE_OP, op_type: "Merge" };

const PUSH_TARGET = aPushTarget("origin", "feature");

function err(code: TrunkError["code"], message = "boom"): TrunkError {
	return { code, message };
}

async function stateWith(
	error: TrunkError,
	kind: RemoteOpKind = "push",
): Promise<RemoteState> {
	const rs = idleRemote();
	await failRemote(rs, host, { kind, error });

	return rs;
}

function propsFor(rs: RemoteState, overrides = {}) {
	return {
		repoPath: "/repo",
		remoteState: rs,
		refreshSignal: 0,
		...overrides,
	};
}

/** The success toasts on screen. */
function announced(): string[] {
	return toasts.items
		.filter(({ kind }) => kind === "success")
		.map(({ message }) => message);
}

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.seedResponse("get_operation_state", NONE_OP);
	host.seedResponse("get_push_target", PUSH_TARGET);
	host.accepts("git_pull", "git_push_force", "git_push_publish");
	host.dialog.confirms();
});

describe("PushRecoveryPrompt", () => {
	it("renders nothing when there is no error", () => {
		const { container } = render(PushRecoveryPrompt, {
			props: propsFor(idleRemote()),
			context: clockContext(),
		});
		expect(container.textContent?.trim()).toBe("");
	});

	it("offers Pull, Force Push and Cancel for a diverged push, naming branch and remote", async () => {
		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("non_fast_forward"))),
			context: clockContext(),
		});

		await waitFor(() => {
			expect(screen.getByText("Force Push")).toBeInTheDocument();
		});
		expect(
			screen.getAllByRole("button").map((button) => button.textContent?.trim()),
		).toEqual(["Pull", "Force Push", "Cancel"]);

		expect(screen.getByRole("alert")).toHaveTextContent(
			"Push to origin rejected because feature has diverged from the remote.",
		);
	});

	it("paints Force Push in the danger tone beside a plain Cancel", async () => {
		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("non_fast_forward"))),
			context: clockContext(),
		});

		await waitFor(() => {
			expect(screen.getByText("Force Push")).toHaveClass("bg-danger-bg");
		});
		expect(screen.getByText("Cancel")).toHaveClass("border-border");
	});

	it("offers Pull and Cancel only on a lease/if-includes refusal", async () => {
		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("push_lease_refused"))),
			context: clockContext(),
		});

		await waitFor(() => {
			expect(screen.getByText("Cancel")).toBeInTheDocument();
		});
		// Force Push would be a guaranteed no-op here, so it must not be offered.
		expect(
			screen.getAllByRole("button").map((button) => button.textContent?.trim()),
		).toEqual(["Pull", "Cancel"]);
		expect(screen.getByRole("alert")).toHaveTextContent(
			"Force push to origin refused because feature has remote commits you haven’t integrated. Pull to include them, then push.",
		);
	});

	it.each(["non_fast_forward", "push_lease_refused"] as const)(
		"pulls once from the banner of a push refused with %s, and pushes nothing more",
		async (code) => {
			render(PushRecoveryPrompt, {
				props: propsFor(await stateWith(err(code))),
				context: clockContext(),
			});

			await fireEvent.click(await screen.findByText("Pull"));

			await waitFor(() =>
				expect(announced()).toEqual([
					"Pulled. Push again to send your commits.",
				]),
			);
			const remoteCalls = host.requests
				.map(({ cmd }) => cmd)
				.filter((cmd) => cmd.startsWith("git_"));
			expect(remoteCalls).toEqual(["git_push", "git_pull"]);
			expect(host.sent("git_pull")).toEqual([{ path: "/repo" }]);
		},
	);
});

describe("PushRecoveryPrompt force push", () => {
	it("confirms once naming branch and remote, then force-pushes", async () => {
		host.dialog.confirms();
		const rs = await stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Force Push"));

		await waitFor(() =>
			expect(host.sent("git_push_force")).toEqual([
				{
					path: "/repo",
					remote: "origin",
					branch: "feature",
				},
			]),
		);
		expect(host.dialog.questions).toHaveLength(1);
		const [message] = host.dialog.questions;
		expect(message).toContain("feature");
		expect(message).toContain("origin");
	});

	// The declined click is an assertion of absence, so it needs a completion
	// barrier: the second, accepted click cannot land before the first has finished.
	it("sends nothing when the confirmation is declined", async () => {
		host.dialog.dismisses();
		const rs = await stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		const forcePush = await screen.findByText("Force Push");
		await fireEvent.click(forcePush);
		await waitFor(() => expect(host.dialog.questions).toHaveLength(1));
		host.dialog.confirms();
		await fireEvent.click(forcePush);

		await waitFor(() => expect(host.sent("git_push_force")).toHaveLength(1));
		expect(host.dialog.questions).toHaveLength(2);
	});

	it("closes as soon as its own pull starts, so no action of its waits on it", async () => {
		const pull = host.holdNextReply("git_pull");
		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("non_fast_forward"))),
			context: clockContext(),
		});

		await fireEvent.click(await screen.findByRole("button", { name: "Pull" }));

		expect(screen.queryByRole("alert")).toBeNull();
		pull.release(null);
	});

	it("reports a successful force push and releases the surface", async () => {
		const rs = await stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Force Push"));

		await waitFor(() =>
			expect(announced()).toEqual(["Force pushed successfully"]),
		);
		expect(rs.running).toBeNull();
	});

	// The recovery banner is already on screen before the click, so this needs a barrier
	// proving the SECOND rejection was recorded.
	it("re-opens the recovery choices when the force push is itself rejected", async () => {
		host.dialog.confirms();
		const rs = await stateWith(err("non_fast_forward", "the original push"));
		host.refuses("git_push_force", err("non_fast_forward", "the force push"));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Force Push"));

		await waitFor(() =>
			expect(rs.failure?.error.message).toBe("the force push"),
		);
		expect(await screen.findByText("Force Push")).toBeInTheDocument();
		expect(
			screen.getAllByRole("button").map((button) => button.textContent?.trim()),
		).toEqual(["Pull", "Force Push", "Cancel"]);
	});

	describe("when the repository left the confirmed branch", () => {
		const REFUSAL = err(
			"push_target_changed",
			"You confirmed a force push of feature to origin, but it would now push main to origin. Nothing was pushed.",
		);

		async function refusedForcePush() {
			const rs = await stateWith(err("non_fast_forward"));
			host.refuses("git_push_force", REFUSAL);

			render(PushRecoveryPrompt, {
				props: propsFor(rs),
				context: clockContext(),
			});
			await fireEvent.click(await screen.findByText("Force Push"));
			await waitFor(() =>
				expect(rs.failure?.error.code).toBe("push_target_changed"),
			);
		}

		it("shows the refusal naming both branches, with only a dismiss control", async () => {
			await refusedForcePush();

			expect(screen.getByRole("alert").textContent).toContain(REFUSAL.message);
			expect(screen.getByText("Dismiss")).toBeInTheDocument();
			expect(screen.getAllByRole("button")).toHaveLength(1);
		});

		it("reports no success", async () => {
			await refusedForcePush();

			expect(announced()).toEqual([]);
		});
	});
});

describe("PushRecoveryPrompt publishing a branch the remote lacks", () => {
	it("says the branch tracks nothing on the remote yet and offers to push and track it", async () => {
		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("no_upstream"))),
			context: clockContext(),
		});

		await screen.findByRole("button", { name: "Push and Track" });

		expect(screen.getByRole("alert")).toHaveTextContent(
			"feature does not track a branch on origin yet.",
		);
		expect(screen.getByRole("button", { name: "Cancel" })).toBeVisible();
	});

	it("pushes the branch to the remote under its own name and reports where", async () => {
		const rs = await stateWith(err("no_upstream"));
		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});

		await fireEvent.click(
			await screen.findByRole("button", { name: "Push and Track" }),
		);

		await waitFor(() =>
			expect(announced()).toEqual(["Pushed feature to origin/feature"]),
		);
		expect(host.sent("git_push_publish")).toEqual([
			{
				path: "/repo",
				remote: "origin",
				branch: "feature",
			},
		]);
		expect(rs.failure).toBeNull();
	});

	it("offers nothing to push when the backend cannot name a remote", async () => {
		host.seedResponse("get_push_target", {
			remote: null,
			branch: aBranchName("feature"),
		});

		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("no_upstream"))),
			context: clockContext(),
		});

		await screen.findByRole("button", { name: "Dismiss" });
		expect(screen.queryByRole("button", { name: "Push and Track" })).toBeNull();
	});
});

describe("PushRecoveryPrompt actionless failures", () => {
	it.each(["auth_failure", "remote_error"] as const)(
		"shows a persistent message with only a dismiss control for %s",
		async (code) => {
			const rs = await stateWith(err(code, "raw failure text"));

			render(PushRecoveryPrompt, {
				props: propsFor(rs),
				context: clockContext(),
			});

			await screen.findByRole("alert");
			expect(screen.getByText("Dismiss")).toBeInTheDocument();
			expect(screen.queryByText("Force Push")).toBeNull();
			expect(screen.getAllByRole("button")).toHaveLength(1);
		},
	);

	it("keeps each line git wrote on a line of its own and wraps a word too long for the banner", async () => {
		const said = "run the tests first\nerror: failed to push some refs";
		const rs = await stateWith(err("remote_error", said));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});

		const text = await screen.findByText(
			(_, node) => node?.textContent === said,
		);
		expect(text).toHaveClass("whitespace-pre-line", "wrap-anywhere");
	});

	it("scrolls what git wrote once it is taller than a dropdown list may grow", async () => {
		const said = Array.from({ length: 200 }, (_, i) => `hook line ${i}`).join(
			"\n",
		);
		const rs = await stateWith(err("remote_error", said));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});

		const text = await screen.findByText(
			(_, node) => node?.textContent === said,
		);
		expect(text).toHaveClass("max-h-dropdown-max", "overflow-y-auto");
	});
});

describe("PushRecoveryPrompt push target", () => {
	it("names the target the backend resolved, in the banner and the confirmation", async () => {
		host.seedResponse("get_push_target", aPushTarget("mirror", "main"));

		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("non_fast_forward"))),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Force Push"));

		expect(screen.getByRole("alert").textContent).toContain("mirror");
		expect(screen.getByRole("alert").textContent).toContain("main");
		await waitFor(() => expect(host.dialog.questions).toHaveLength(1));
		const [message] = host.dialog.questions;
		expect(message).toContain("mirror");
		expect(message).toContain("main");
	});

	// Git bans ASCII space in a refname but permits U+2028/U+2029/NBSP and the bidi
	// overrides, and AppKit lays the separators out as hard breaks — so a cloned branch
	// name can add its own lines to the dialog. Splitting on "\n" alone cannot see that.
	const RENDERED_BREAK = /[\n\r\u2028\u2029\u0085]/;

	async function confirmationFor(branch: string, remote = "origin") {
		host.seedResponse("get_push_target", aPushTarget(remote, branch));

		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("non_fast_forward"))),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Force Push"));
		await waitFor(() => expect(host.dialog.questions).toHaveLength(1));

		return host.dialog.questions[0];
	}

	it("renders four lines whatever separators the refname carries", async () => {
		const message = await confirmationFor(
			"main\u2028Nothing will be overwritten — a dry run",
		);

		expect(message.split(RENDERED_BREAK)).toHaveLength(4);
	});

	it("still names the branch and the remote after neutralising separators", async () => {
		const message = await confirmationFor("main\u2028injected");

		expect(message).toContain("main");
		expect(message).toContain("Remote: origin");
	});

	it("caps an overlong refname at the rendered limit", async () => {
		const message = await confirmationFor("x".repeat(200));

		const branchLine = message
			.split(RENDERED_BREAK)
			.find((l) => l.startsWith("Branch: "));
		expect(branchLine).toHaveLength("Branch: ".length + 61);
	});

	it("sends the raw refname, not the one the display capped", async () => {
		const branch = "x".repeat(200);

		await confirmationFor(branch);

		await waitFor(() =>
			expect(host.sent("git_push_force")).toEqual([
				{
					path: "/repo",
					remote: "origin",
					branch,
				},
			]),
		);
	});

	it("offers no Force Push when the backend cannot name a target", async () => {
		host.seedResponse("get_push_target", { remote: null, branch: null });

		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("non_fast_forward"))),
			context: clockContext(),
		});

		await screen.findByRole("alert");
		expect(screen.queryByText("Force Push")).toBeNull();
		expect(screen.getAllByRole("button")).toHaveLength(1);
	});
});

describe("PushRecoveryPrompt when the failed operation was not a push", () => {
	it.each([
		["a rejected fetch", "non_fast_forward", "fetch"],
		["a pull with no upstream", "no_upstream", "pull"],
	] as const)(
		"offers no recovery actions after %s",
		async (_name, code, kind) => {
			const rs = await stateWith(err(code), kind);

			render(PushRecoveryPrompt, {
				props: propsFor(rs),
				context: clockContext(),
			});

			await screen.findByRole("alert");
			expect(screen.getByText("Dismiss")).toBeInTheDocument();
			expect(screen.queryByText("Force Push")).toBeNull();
			expect(screen.getAllByRole("button")).toHaveLength(1);
		},
	);
});

describe("PushRecoveryPrompt while the menu talks to the remote", () => {
	it("keeps naming the failed pull after a push from a menu", async () => {
		host.refuses("git_pull", err("no_upstream"));
		const rs = idleRemote();
		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		await rs.run("git_pull", { path: "/repo" }, "Pulled");
		await screen.findByText("This branch has no upstream on the remote");

		await rs.runAs("push", () => Promise.resolve());

		await tick();
		expect(
			screen.getByText("This branch has no upstream on the remote"),
		).toBeInTheDocument();
		expect(screen.queryByText("Push and Track")).toBeNull();
	});
});

describe("PushRecoveryPrompt scoping and clearing", () => {
	it("renders a surface only for the tab whose remote state carries the error (C17)", async () => {
		const withError = await stateWith(err("non_fast_forward"));
		const clean = idleRemote();

		render(PushRecoveryPrompt, {
			props: propsFor(withError),
			context: clockContext(),
		});
		render(PushRecoveryPrompt, {
			props: propsFor(clean),
			context: clockContext(),
		});

		await waitFor(() =>
			expect(screen.getByRole("alert")).toHaveTextContent("feature"),
		);
	});

	it("clears the error when dismissed (C18)", async () => {
		const rs = await stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Cancel"));

		expect(rs.failure).toBeNull();
	});

	it.each([
		["rebase_conflict", REBASE_OP],
		["merge_conflict", MERGE_OP],
	] as const)(
		"keeps a pull stopped on %s up only while that operation is in progress",
		async (code, stopped) => {
			let op = stopped;
			host.answers("get_operation_state", () => op);
			const rs = await stateWith(err(code), "pull");
			const props = reactiveProps(propsFor(rs));
			const clock = new FakeScheduler();
			render(PushRecoveryPrompt, { props, context: clockContext(clock) });
			await screen.findByRole("alert");

			op = NONE_OP;
			props.refreshSignal = 1;
			await waitFor(() => expect(clock.pending).toBe(1));
			clock.flush();

			await waitFor(() => expect(rs.failure).toBeNull());
		},
	);

	it("hides the surface when a subsequent successful op clears the error (C18)", async () => {
		const rs = await stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		await screen.findByRole("alert");

		await rs.run("git_pull", { path: "/repo" }, "Pulled");

		await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
	});
});

// svelte's own mount + a fine-grained $state props object: testing-library's
// rerender replaces its whole props object, re-running EVERY effect, so it cannot
// prove the gate depends on refreshSignal
// (memory: testing_library_rerender_reruns_effects).
describe("PushRecoveryPrompt gate liveness", () => {
	let target: HTMLElement;
	let app: Record<string, unknown>;

	beforeEach(() => {
		target = document.body.appendChild(document.createElement("div"));
	});

	afterEach(() => {
		unmount(app);
		target.remove();
	});

	it("restores the recovery actions once the repo change clears the merge", async () => {
		let op = MERGE_OP;
		host.answers("get_operation_state", () => op);
		const props = reactiveProps(
			propsFor(await stateWith(err("non_fast_forward"))),
		);
		const clock = new FakeScheduler();
		app = mount(PushRecoveryPrompt, {
			target,
			props,
			context: clockContext(clock),
		});
		await screen.findByText("Dismiss");

		op = NONE_OP;
		props.refreshSignal = 1;
		await waitFor(() => expect(clock.pending).toBe(1));
		clock.flush();

		expect(await screen.findByText("Force Push")).toBeInTheDocument();
	});

	it("admits one operation probe and one catch-up while events continue", async () => {
		const scheduler = new FakeScheduler();
		const first = host.holdNextReply("get_operation_state");
		const catchUp = host.holdNextReply("get_operation_state");
		const props = reactiveProps(
			propsFor(await stateWith(err("non_fast_forward"))),
		);
		app = mount(PushRecoveryPrompt, {
			target,
			props,
			context: clockContext(scheduler),
		});
		await tick();

		for (let signal = 1; signal <= 5; signal += 1) {
			props.refreshSignal = signal;
			await tick();
		}
		expect(host.sent("get_operation_state")).toHaveLength(1);

		first.release(MERGE_OP);
		await waitFor(() => expect(scheduler.pending).toBe(1));
		scheduler.advanceBy(200);

		expect(host.sent("get_operation_state")).toHaveLength(2);
		catchUp.release(NONE_OP);
	});
});

describe("PushRecoveryPrompt when the operation-state probe fails", () => {
	it("offers no Force Push", async () => {
		host.refuses("get_operation_state", err("not_open", "repo closed"));

		render(PushRecoveryPrompt, {
			props: propsFor(await stateWith(err("non_fast_forward"))),
			context: clockContext(),
		});

		await screen.findByRole("alert");
		expect(screen.queryByText("Force Push")).toBeNull();
		expect(screen.getAllByRole("button")).toHaveLength(1);
	});
});

describe("PushRecoveryPrompt defensive gate", () => {
	it("shows a message, not recovery actions, when a diverged push fails mid-operation", async () => {
		const rs = await stateWith(err("non_fast_forward"));
		host.seedResponse("get_operation_state", REBASE_OP);

		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});

		await screen.findByRole("alert");
		expect(screen.getByText("Dismiss")).toBeInTheDocument();
		expect(screen.queryByText("Force Push")).toBeNull();
		expect(screen.getAllByRole("button")).toHaveLength(1);
	});
});

describe("PushRecoveryPrompt when a superseded probe resolves late", () => {
	it("keeps the target the current probe reported", async () => {
		const superseded = host.holdNextReply("get_push_target");
		const current = host.holdNextReply("get_push_target");
		const rs = await stateWith(err("non_fast_forward"));
		render(PushRecoveryPrompt, {
			props: propsFor(rs),
			context: clockContext(),
		});
		await screen.findByRole("alert");

		await failRemote(rs, host, {
			kind: "push",
			error: err("non_fast_forward", "a second push failed"),
		});
		current.release(aPushTarget("origin", "current-branch"));
		await waitFor(() => {
			expect(screen.getByRole("alert").textContent).toContain("current-branch");
		});
		superseded.release(aPushTarget("origin", "superseded-branch"));
		await superseded.entered;
		await tick();

		expect(screen.getByRole("alert").textContent).toContain("current-branch");
		expect(screen.getByRole("alert").textContent).not.toContain(
			"superseded-branch",
		);
	});
});
