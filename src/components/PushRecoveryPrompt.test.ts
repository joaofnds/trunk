import { ask } from "@tauri-apps/plugin-dialog";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { mount, tick, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { reactiveProps } from "../__tests__/helpers/reactive-props.svelte.js";
import { safeInvoke, type TrunkError } from "../lib/invoke.js";
import { runRemoteOp, whileRemoteRuns } from "../lib/remote-op.js";
import {
	createRemoteState,
	type RemoteState,
} from "../lib/remote-state.svelte.js";
import { SCHEDULER } from "../lib/scheduler.js";
import { showToast } from "../lib/toast.svelte.js";
import PushRecoveryPrompt from "./PushRecoveryPrompt.svelte";

vi.mock("../lib/invoke.js", async (importActual) => ({
	...(await importActual<typeof import("../lib/invoke.js")>()),
	safeInvoke: vi.fn(),
}));
vi.mock("../lib/toast.svelte.js", () => ({ showToast: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ ask: vi.fn() }));

const mockInvoke = vi.mocked(safeInvoke);
const mockToast = vi.mocked(showToast);
const mockAsk = vi.mocked(ask);

const NONE_OP = {
	op_type: "None",
	source_branch: null,
	target_branch: null,
	onto_oid: null,
	progress: null,
	rebase_message: null,
	commit: null,
};

const REBASE_OP = { ...NONE_OP, op_type: "Rebase" };
const MERGE_OP = { ...NONE_OP, op_type: "Merge" };

const PUSH_TARGET = { remote: "origin", branch: "feature" };

function err(code: TrunkError["code"], message = "boom"): TrunkError {
	return { code, message };
}

function stateWith(
	error: TrunkError | null,
	failedOp: RemoteState["failedOp"] = "push",
) {
	const rs = createRemoteState();
	rs.error = error;
	rs.failedOp = failedOp;
	return rs;
}

function propsFor(rs: ReturnType<typeof createRemoteState>, overrides = {}) {
	return {
		repoPath: "/repo",
		remoteState: rs,
		refreshSignal: 0,
		...overrides,
	};
}

function deferred<T>() {
	let resolve!: (value: T) => void;
	const promise = new Promise<T>((r) => {
		resolve = r;
	});
	return { promise, resolve };
}

type InvokeResponder = () => Promise<unknown>;

const DEFAULT_RESPONSES: Record<string, InvokeResponder> = {
	get_operation_state: () => Promise.resolve(NONE_OP),
	get_push_target: () => Promise.resolve(PUSH_TARGET),
};

// The sole `mockImplementation`: every arrange varies one command against these
// defaults, so a test says which response it cares about and nothing else.
function respondWith(overrides: Record<string, InvokeResponder> = {}) {
	const responders = new Map(
		Object.entries({ ...DEFAULT_RESPONSES, ...overrides }),
	);
	mockInvoke.mockImplementation(
		(cmd) => responders.get(cmd)?.() ?? Promise.resolve(undefined),
	);
}

beforeEach(() => {
	mockInvoke.mockReset();
	respondWith();
	mockToast.mockReset();
	mockAsk.mockReset();
	mockAsk.mockResolvedValue(true);
});

describe("PushRecoveryPrompt", () => {
	it("renders nothing when there is no error", () => {
		const { container } = render(PushRecoveryPrompt, {
			props: propsFor(stateWith(null)),
		});
		expect(container.textContent?.trim()).toBe("");
	});

	it("offers Pull, Force Push and Cancel for a diverged push, naming branch and remote", async () => {
		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("non_fast_forward"))),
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
			props: propsFor(stateWith(err("non_fast_forward"))),
		});

		await waitFor(() => {
			expect(screen.getByText("Force Push")).toHaveClass("bg-danger-bg");
		});
		expect(screen.getByText("Cancel")).toHaveClass("border-border");
	});

	it("offers Pull and Cancel only on a lease/if-includes refusal", async () => {
		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("push_lease_refused"))),
		});

		await waitFor(() => {
			expect(screen.getByText("Cancel")).toBeInTheDocument();
		});
		// Force Push would be a guaranteed no-op here, so it must not be offered (D7).
		expect(
			screen.getAllByRole("button").map((button) => button.textContent?.trim()),
		).toEqual(["Pull", "Cancel"]);
		expect(screen.getByRole("alert")).toHaveTextContent(
			"Force push to origin refused because feature has remote commits you haven’t integrated. Pull to include them, then push.",
		);
	});

	it.each(["non_fast_forward", "push_lease_refused"] as const)(
		"pulls once from the banner of a push refused with %s, and pushes nothing",
		async (code) => {
			render(PushRecoveryPrompt, {
				props: propsFor(stateWith(err(code))),
			});

			await fireEvent.click(await screen.findByText("Pull"));

			await waitFor(() =>
				expect(mockToast).toHaveBeenCalledWith(
					"Pulled. Push again to send your commits.",
					"success",
				),
			);
			const remoteCalls = mockInvoke.mock.calls
				.map(([cmd]) => cmd)
				.filter((cmd) => cmd.startsWith("git_"));
			expect(remoteCalls).toEqual(["git_pull"]);
			expect(mockInvoke).toHaveBeenCalledWith("git_pull", { path: "/repo" });
		},
	);
});

describe("PushRecoveryPrompt force push", () => {
	it("confirms once naming branch and remote, then force-pushes", async () => {
		mockAsk.mockResolvedValue(true);
		const rs = stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, { props: propsFor(rs) });
		await fireEvent.click(await screen.findByText("Force Push"));

		await waitFor(() =>
			expect(mockInvoke).toHaveBeenCalledWith("git_push_force", {
				path: "/repo",
				remote: "origin",
				branch: "feature",
			}),
		);
		expect(mockAsk).toHaveBeenCalledTimes(1);
		const message = mockAsk.mock.calls[0][0] as string;
		expect(message).toContain("feature");
		expect(message).toContain("origin");
	});

	// The declined click is an assertion of absence, so it needs a completion
	// barrier: the second, accepted click cannot land before the first has finished.
	it("sends nothing when the confirmation is declined", async () => {
		mockAsk.mockResolvedValueOnce(false).mockResolvedValueOnce(true);
		const rs = stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, { props: propsFor(rs) });
		const forcePush = await screen.findByText("Force Push");
		await fireEvent.click(forcePush);
		await waitFor(() => expect(mockAsk).toHaveBeenCalledTimes(1));
		await fireEvent.click(forcePush);

		await waitFor(() => expect(mockAsk).toHaveBeenCalledTimes(2));
		expect(
			mockInvoke.mock.calls.filter(([cmd]) => cmd === "git_push_force"),
		).toHaveLength(1);
	});

	it("closes as soon as its own pull starts, so no action of its waits on it", async () => {
		const pull = deferred<null>();
		respondWith({ git_pull: () => pull.promise });
		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("non_fast_forward"))),
		});

		await fireEvent.click(await screen.findByRole("button", { name: "Pull" }));

		expect(screen.queryByRole("alert")).toBeNull();
		pull.resolve(null);
	});

	it("reports a successful force push and releases the surface", async () => {
		const rs = stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, { props: propsFor(rs) });
		await fireEvent.click(await screen.findByText("Force Push"));

		await waitFor(() =>
			expect(mockToast).toHaveBeenCalledWith(
				"Force pushed successfully",
				"success",
			),
		);
		expect(rs.isRunning).toBe(false);
	});

	// The recovery banner is already on screen before the click, so this needs a barrier
	// proving the SECOND rejection was recorded. Compare by value, not identity: the
	// $state proxy means `rs.error` is never reference-equal to what was assigned.
	it("re-opens the recovery choices when the force push is itself rejected", async () => {
		mockAsk.mockResolvedValue(true);
		const rs = stateWith(err("non_fast_forward", "the original push"));
		respondWith({
			git_push_force: () =>
				Promise.reject(err("non_fast_forward", "the force push")),
		});

		render(PushRecoveryPrompt, { props: propsFor(rs) });
		await fireEvent.click(await screen.findByText("Force Push"));

		await waitFor(() => expect(rs.error?.message).toBe("the force push"));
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
			const rs = stateWith(err("non_fast_forward"));
			respondWith({ git_push_force: () => Promise.reject(REFUSAL) });

			render(PushRecoveryPrompt, { props: propsFor(rs) });
			await fireEvent.click(await screen.findByText("Force Push"));
			await waitFor(() => expect(rs.error?.code).toBe("push_target_changed"));
		}

		it("shows the refusal naming both branches, with only a dismiss control", async () => {
			await refusedForcePush();

			expect(screen.getByRole("alert").textContent).toContain(REFUSAL.message);
			expect(screen.getByText("Dismiss")).toBeInTheDocument();
			expect(screen.getAllByRole("button")).toHaveLength(1);
		});

		it("reports no success", async () => {
			await refusedForcePush();

			expect(mockToast).not.toHaveBeenCalled();
		});
	});
});

describe("PushRecoveryPrompt publishing a branch the remote lacks", () => {
	it("says the branch tracks nothing on the remote yet and offers to push and track it", async () => {
		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("no_upstream"))),
		});

		await screen.findByRole("button", { name: "Push and Track" });

		expect(screen.getByRole("alert")).toHaveTextContent(
			"feature does not track a branch on origin yet.",
		);
		expect(screen.getByRole("button", { name: "Cancel" })).toBeVisible();
	});

	it("pushes the branch to the remote under its own name and reports where", async () => {
		const rs = stateWith(err("no_upstream"));
		render(PushRecoveryPrompt, { props: propsFor(rs) });

		await fireEvent.click(
			await screen.findByRole("button", { name: "Push and Track" }),
		);

		await waitFor(() =>
			expect(mockToast).toHaveBeenCalledWith(
				"Pushed feature to origin/feature",
				"success",
			),
		);
		expect(mockInvoke).toHaveBeenCalledWith("git_push_publish", {
			path: "/repo",
			remote: "origin",
			branch: "feature",
		});
		expect(rs.error).toBeNull();
	});

	it("offers nothing to push when the backend cannot name a remote", async () => {
		respondWith({
			get_push_target: () =>
				Promise.resolve({ remote: null, branch: "feature" }),
		});

		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("no_upstream"))),
		});

		await screen.findByRole("button", { name: "Dismiss" });
		expect(screen.queryByRole("button", { name: "Push and Track" })).toBeNull();
	});
});

describe("PushRecoveryPrompt actionless failures", () => {
	it.each(["auth_failure", "remote_error"] as const)(
		"shows a persistent message with only a dismiss control for %s",
		async (code) => {
			const rs = stateWith(err(code, "raw failure text"));

			render(PushRecoveryPrompt, { props: propsFor(rs) });

			await screen.findByRole("alert");
			expect(screen.getByText("Dismiss")).toBeInTheDocument();
			expect(screen.queryByText("Force Push")).toBeNull();
			expect(screen.getAllByRole("button")).toHaveLength(1);
		},
	);

	it("keeps each line git wrote on a line of its own and wraps a word too long for the banner", async () => {
		const said = "run the tests first\nerror: failed to push some refs";
		const rs = stateWith(err("remote_error", said));

		render(PushRecoveryPrompt, { props: propsFor(rs) });

		const text = await screen.findByText(
			(_, node) => node?.textContent === said,
		);
		expect(text).toHaveClass("whitespace-pre-line", "wrap-anywhere");
	});

	it("scrolls what git wrote once it is taller than a dropdown list may grow", async () => {
		const said = Array.from({ length: 200 }, (_, i) => `hook line ${i}`).join(
			"\n",
		);
		const rs = stateWith(err("remote_error", said));

		render(PushRecoveryPrompt, { props: propsFor(rs) });

		const text = await screen.findByText(
			(_, node) => node?.textContent === said,
		);
		expect(text).toHaveClass("max-h-dropdown-max", "overflow-y-auto");
	});
});

describe("PushRecoveryPrompt push target", () => {
	it("names the target the backend resolved, in the banner and the confirmation", async () => {
		respondWith({
			get_push_target: () =>
				Promise.resolve({ remote: "mirror", branch: "main" }),
		});

		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("non_fast_forward"))),
		});
		await fireEvent.click(await screen.findByText("Force Push"));

		expect(screen.getByRole("alert").textContent).toContain("mirror");
		expect(screen.getByRole("alert").textContent).toContain("main");
		await waitFor(() => expect(mockAsk).toHaveBeenCalled());
		const message = mockAsk.mock.calls[0][0] as string;
		expect(message).toContain("mirror");
		expect(message).toContain("main");
	});

	// Git bans ASCII space in a refname but permits U+2028/U+2029/NBSP and the bidi
	// overrides, and AppKit lays the separators out as hard breaks — so a cloned branch
	// name can add its own lines to the dialog. Splitting on "\n" alone cannot see that.
	const RENDERED_BREAK = /[\n\r\u2028\u2029\u0085]/;

	async function confirmationFor(branch: string, remote = "origin") {
		respondWith({ get_push_target: () => Promise.resolve({ remote, branch }) });

		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("non_fast_forward"))),
		});
		await fireEvent.click(await screen.findByText("Force Push"));
		await waitFor(() => expect(mockAsk).toHaveBeenCalled());

		return mockAsk.mock.calls[0][0] as string;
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
			expect(mockInvoke).toHaveBeenCalledWith("git_push_force", {
				path: "/repo",
				remote: "origin",
				branch,
			}),
		);
	});

	it("offers no Force Push when the backend cannot name a target", async () => {
		respondWith({
			get_push_target: () => Promise.resolve({ remote: null, branch: null }),
		});

		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("non_fast_forward"))),
		});

		await screen.findByRole("alert");
		expect(screen.queryByText("Force Push")).toBeNull();
		expect(screen.getAllByRole("button")).toHaveLength(1);
	});
});

describe("PushRecoveryPrompt when the failed operation was not a push", () => {
	it.each([
		["a rejected fetch", "non_fast_forward", "fetch"],
		["a rejected unrecorded operation", "non_fast_forward", null],
		["a pull with no upstream", "no_upstream", "pull"],
	] as const)(
		"offers no recovery actions after %s",
		async (_name, code, failedOp) => {
			const rs = stateWith(err(code), failedOp);

			render(PushRecoveryPrompt, { props: propsFor(rs) });

			await screen.findByRole("alert");
			expect(screen.getByText("Dismiss")).toBeInTheDocument();
			expect(screen.queryByText("Force Push")).toBeNull();
			expect(screen.getAllByRole("button")).toHaveLength(1);
		},
	);
});

describe("PushRecoveryPrompt while the menu talks to the remote", () => {
	it("keeps naming the failed pull after a push from a menu", async () => {
		respondWith({ git_pull: () => Promise.reject(err("no_upstream")) });
		const rs = createRemoteState();
		render(PushRecoveryPrompt, { props: propsFor(rs) });
		await runRemoteOp(rs, "git_pull", { path: "/repo" }, "Pulled");
		await screen.findByText("This branch has no upstream on the remote");

		await whileRemoteRuns(rs, "push", () => Promise.resolve());

		await tick();
		expect(
			screen.getByText("This branch has no upstream on the remote"),
		).toBeInTheDocument();
		expect(screen.queryByText("Push and Track")).toBeNull();
	});
});

describe("PushRecoveryPrompt scoping and clearing", () => {
	it("renders a surface only for the tab whose remote state carries the error (C17)", async () => {
		const withError = stateWith(err("non_fast_forward"));
		const clean = stateWith(null);

		render(PushRecoveryPrompt, {
			props: propsFor(withError),
		});
		render(PushRecoveryPrompt, { props: propsFor(clean) });

		await waitFor(() => expect(screen.getAllByRole("alert")).toHaveLength(1));
		expect(screen.getByRole("alert").textContent).toContain("feature");
	});

	it("clears the error when dismissed (C18)", async () => {
		const rs = stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, { props: propsFor(rs) });
		await fireEvent.click(await screen.findByText("Cancel"));

		expect(rs.error).toBeNull();
	});

	it.each([
		["rebase_conflict", REBASE_OP],
		["merge_conflict", MERGE_OP],
	] as const)(
		"keeps a pull stopped on %s up only while that operation is in progress",
		async (code, stopped) => {
			let op: unknown = stopped;
			respondWith({ get_operation_state: () => Promise.resolve(op) });
			const rs = stateWith(err(code), "pull");
			const props = reactiveProps(propsFor(rs));
			render(PushRecoveryPrompt, { props });
			await screen.findByRole("alert");

			op = NONE_OP;
			props.refreshSignal = 1;

			await waitFor(() => expect(rs.error).toBeNull());
		},
	);

	it("hides the surface when a subsequent successful op clears the error (C18)", async () => {
		const rs = stateWith(err("non_fast_forward"));

		render(PushRecoveryPrompt, { props: propsFor(rs) });
		await screen.findByRole("alert");

		// A later successful remote op resets error at the start of runRemote.
		rs.error = null;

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
		let op: unknown = MERGE_OP;
		respondWith({ get_operation_state: () => Promise.resolve(op) });
		const props = reactiveProps(propsFor(stateWith(err("non_fast_forward"))));
		app = mount(PushRecoveryPrompt, { target, props });
		await screen.findByText("Dismiss");

		op = NONE_OP;
		props.refreshSignal = 1;

		expect(await screen.findByText("Force Push")).toBeInTheDocument();
	});

	it("admits one operation probe and one catch-up while events continue", async () => {
		const scheduler = new FakeScheduler();
		const first = deferred<typeof NONE_OP>();
		const catchUp = deferred<typeof NONE_OP>();
		const probes = [first.promise, catchUp.promise];
		respondWith({
			get_operation_state: () => probes.shift() ?? Promise.resolve(NONE_OP),
		});
		const props = reactiveProps(propsFor(stateWith(err("non_fast_forward"))));
		app = mount(PushRecoveryPrompt, {
			target,
			props,
			context: new Map([[SCHEDULER, scheduler]]),
		});
		await tick();

		for (let signal = 1; signal <= 5; signal += 1) {
			props.refreshSignal = signal;
			await tick();
		}
		expect(
			mockInvoke.mock.calls.filter(([cmd]) => cmd === "get_operation_state"),
		).toHaveLength(1);

		first.resolve(MERGE_OP);
		await tick();
		await Promise.resolve();
		scheduler.advanceBy(200);
		await tick();
		expect(
			mockInvoke.mock.calls.filter(([cmd]) => cmd === "get_operation_state"),
		).toHaveLength(2);
		catchUp.resolve(NONE_OP);
	});
});

describe("PushRecoveryPrompt when the operation-state probe fails", () => {
	it("offers no Force Push", async () => {
		respondWith({
			get_operation_state: () => Promise.reject(err("not_open", "repo closed")),
		});

		render(PushRecoveryPrompt, {
			props: propsFor(stateWith(err("non_fast_forward"))),
		});

		await screen.findByRole("alert");
		expect(screen.queryByText("Force Push")).toBeNull();
		expect(screen.getAllByRole("button")).toHaveLength(1);
	});
});

describe("PushRecoveryPrompt defensive gate (D6)", () => {
	it("shows a message, not recovery actions, when a diverged push fails mid-operation", async () => {
		const rs = stateWith(err("non_fast_forward"));
		respondWith({ get_operation_state: () => Promise.resolve(REBASE_OP) });

		render(PushRecoveryPrompt, { props: propsFor(rs) });

		await screen.findByRole("alert");
		expect(screen.getByText("Dismiss")).toBeInTheDocument();
		expect(screen.queryByText("Force Push")).toBeNull();
		expect(screen.getAllByRole("button")).toHaveLength(1);
	});
});

describe("PushRecoveryPrompt when a superseded probe resolves late", () => {
	it("keeps the target the current probe reported", async () => {
		const superseded = deferred<typeof PUSH_TARGET>();
		const current = deferred<typeof PUSH_TARGET>();
		const probes = [superseded.promise, current.promise];
		respondWith({
			get_push_target: () => probes.shift() ?? Promise.resolve(PUSH_TARGET),
		});
		const rs = stateWith(err("non_fast_forward"));
		render(PushRecoveryPrompt, { props: propsFor(rs) });
		await screen.findByRole("alert");

		rs.error = err("non_fast_forward", "a second push failed");
		current.resolve({ remote: "origin", branch: "current-branch" });
		await waitFor(() => {
			expect(screen.getByRole("alert").textContent).toContain("current-branch");
		});
		superseded.resolve({ remote: "origin", branch: "superseded-branch" });
		await superseded.promise;
		await tick();

		expect(screen.getByRole("alert").textContent).toContain("current-branch");
		expect(screen.getByRole("alert").textContent).not.toContain(
			"superseded-branch",
		);
	});
});
