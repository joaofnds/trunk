import { beforeEach, describe, expect, it } from "vitest";
import {
	failRemote,
	idleRemote,
	remoteRunning,
} from "../../__tests__/helpers/remote-state.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toasts } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import { RemoteState } from "./remote-state.svelte.js";

const TO_ORIGIN = { path: "/repo", remote: "origin", branch: "main" };
const REJECTED = { code: "non_fast_forward", message: "rejected" } as const;

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts(
		"git_push",
		"git_push_force",
		"git_push_publish",
		"git_pull",
		"git_fetch",
	);
});

describe(RemoteState, () => {
	it("starts idle with nothing failed", () => {
		const remoteState = idleRemote();

		expect(remoteState.running).toBeNull();
		expect(remoteState.failure).toBeNull();
	});

	describe("run", () => {
		it.each([
			["git_push", "push"],
			["git_push_force", "push"],
			["git_push_publish", "push"],
			["git_pull", "pull"],
			["git_fetch", "fetch"],
		] as const)("shows %s as a running %s", async (command, kind) => {
			const remoteState = idleRemote();
			const reply = host.holdNextReply(command);

			const running = remoteState.run(command, TO_ORIGIN, "done");
			await reply.entered;

			expect(remoteState.running).toBe(kind);
			reply.release(null);
			await running;
			expect(remoteState.running).toBeNull();
		});

		it("clears a previous failure when a new operation starts", async () => {
			const remoteState = idleRemote();
			await failRemote(remoteState, host, { kind: "push", error: REJECTED });

			await remoteState.pull("/repo");

			expect(remoteState.failure).toBeNull();
		});

		it("keeps a failure that is not Trunk's own describable", async () => {
			host.holdNextReply("git_pull").reject("a bare string, not a TrunkError");
			const remoteState = idleRemote();

			await remoteState.pull("/repo");

			expect(remoteState.failure?.error.message).toContain("a bare string");
		});

		it.each([
			["git_push_publish", "push"],
			["git_pull", "pull"],
			["git_fetch", "fetch"],
		] as const)("reports a failed %s as a %s", async (command, kind) => {
			host.refuses(command, REJECTED);
			const remoteState = idleRemote();

			await remoteState.run(command, TO_ORIGIN, "done");

			expect(remoteState.failure).toEqual({
				kind,
				error: new TrunkError(REJECTED),
			});
		});

		describe("when an operation already runs", () => {
			it("sends nothing and leaves the running one marked", async () => {
				const remoteState = remoteRunning("pull");

				await remoteState.run("git_push", { path: "/repo" }, "done");

				expect(remoteState.running).toBe("pull");
				expect(host.requests).toEqual([]);
			});

			it("says so", async () => {
				const remoteState = remoteRunning("pull");

				await remoteState.run("git_push", { path: "/repo" }, "done");

				expect(toasts.items).toMatchObject([
					{ kind: "error", message: "A remote operation is already running" },
				]);
			});
		});

		describe("when the tab closed meanwhile", () => {
			it("names the repository of the operation that finished", async () => {
				const remoteState = idleRemote();
				remoteState.tabClosed("trunk");

				await remoteState.run("git_push", { path: "/repo" }, "done");

				expect(toasts.items).toMatchObject([
					{
						kind: "success",
						message: "The push from trunk finished after its tab closed.",
					},
				]);
			});

			it("names the repository of the operation that failed", async () => {
				const remoteState = idleRemote();
				remoteState.tabClosed("trunk");

				await failRemote(remoteState, host, { kind: "pull", error: REJECTED });

				expect(toasts.items).toMatchObject([
					{
						kind: "error",
						message: expect.stringContaining(
							"The pull from trunk failed after its tab closed.",
						),
					},
				]);
			});
		});
	});

	describe("runAs", () => {
		it("marks the tab busy with its operation until the operation ends", async () => {
			const remoteState = idleRemote();

			const during = await remoteState.runAs(
				"push",
				async () => remoteState.running,
			);

			expect(during).toBe("push");
			expect(remoteState.running).toBeNull();
		});

		it("drops the busy mark when the operation fails, and passes the failure on", async () => {
			const remoteState = idleRemote();
			const refused = new TrunkError({ code: "push_declined", message: "no" });

			await expect(
				remoteState.runAs("push", () => Promise.reject(refused)),
			).rejects.toBe(refused);
			expect(remoteState.running).toBeNull();
		});

		it("leaves the failure standing, since only run reports there", async () => {
			const remoteState = idleRemote();
			await failRemote(remoteState, host, { kind: "push", error: REJECTED });

			await remoteState.runAs("push", () => Promise.resolve());

			expect(remoteState.failure).toEqual({
				kind: "push",
				error: new TrunkError(REJECTED),
			});
		});

		it("refuses a second operation while one runs, and keeps the first one marked", async () => {
			const remoteState = remoteRunning("pull");
			let started = false;

			const second = remoteState.runAs("push", async () => {
				started = true;
			});

			await expect(second).rejects.toMatchObject({ code: "op_in_progress" });
			expect(started).toBe(false);
			expect(remoteState.running).toBe("pull");
		});
	});
});
