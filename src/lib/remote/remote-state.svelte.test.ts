import { beforeEach, describe, expect, it } from "vitest";
import { aFetchReport } from "../../__tests__/helpers/fetch-report.js";
import { aStopOf, UP_TO_DATE } from "../../__tests__/helpers/outcomes.js";
import { aPull } from "../../__tests__/helpers/pulled.js";
import {
	aFailureOf,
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
	host.accepts("git_push", "git_push_force", "git_push_publish", "git_fetch");
	host.seedResponse("git_pull", aPull());
});

describe(RemoteState, () => {
	it("starts idle with nothing to read", () => {
		const remoteState = idleRemote();

		expect(remoteState.running).toBeNull();
		expect(remoteState.notice).toBeNull();
	});

	describe("run", () => {
		it.each([
			["git_push_force", "push"],
			["git_push_publish", "push"],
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

			expect(remoteState.notice).toBeNull();
		});

		it("keeps a failure that is not Trunk's own describable", async () => {
			host.holdNextReply("git_pull").reject("a bare string, not a TrunkError");
			const remoteState = idleRemote();

			await remoteState.pull("/repo");

			expect(remoteState.notice).toMatchObject({
				error: { message: "a bare string, not a TrunkError" },
			});
		});

		it.each([
			["git_push_publish", "push"],
			["git_fetch", "fetch"],
		] as const)("reports a failed %s as a %s", async (command, kind) => {
			host.refuses(command, REJECTED);
			const remoteState = idleRemote();

			await remoteState.run(command, TO_ORIGIN, "done");

			expect(remoteState.notice).toEqual(aFailureOf(kind, REJECTED));
		});

		describe("when an operation already runs", () => {
			it("sends nothing and leaves the running one marked", async () => {
				const remoteState = remoteRunning("pull");

				await remoteState.push("/repo");

				expect(remoteState.running).toBe("pull");
				expect(host.requests).toEqual([]);
			});

			it("says so", async () => {
				const remoteState = remoteRunning("pull");

				await remoteState.push("/repo");

				expect(toasts.items).toMatchObject([
					{ kind: "error", message: "A remote operation is already running" },
				]);
			});
		});

		describe("when the tab closed meanwhile", () => {
			it("names the repository of the operation that finished", async () => {
				const remoteState = idleRemote();
				remoteState.tabClosed("trunk");

				await remoteState.push("/repo");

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
							"Could not finish the pull from trunk after its tab closed because",
						),
					},
				]);
			});
		});
	});

	describe("push", () => {
		it("shows a running push until it ends", async () => {
			const remoteState = idleRemote();
			const reply = host.holdNextReply("git_push");

			const running = remoteState.push("/repo");
			await reply.entered;

			expect(remoteState.running).toBe("push");
			reply.release("something");
			await running;
			expect(remoteState.running).toBeNull();
		});

		it("says that it sent the commits", async () => {
			host.seedResponse("git_push", "something");

			await idleRemote().push("/repo");

			expect(toasts.items).toMatchObject([
				{ kind: "success", message: "Pushed successfully" },
			]);
		});

		it("says so where the remote had every commit", async () => {
			host.seedResponse("git_push", "nothing");

			await idleRemote().push("/repo");

			expect(toasts.items).toMatchObject([
				{ kind: "success", message: "Nothing to push" },
			]);
		});
	});

	describe("pull", () => {
		it("shows a running pull until it ends", async () => {
			const remoteState = idleRemote();
			const reply = host.holdNextReply("git_pull");

			const running = remoteState.pull("/repo");
			await reply.entered;

			expect(remoteState.running).toBe("pull");
			reply.release(aPull());
			await running;
			expect(remoteState.running).toBeNull();
		});

		it("says a pull that landed did, and leaves nothing to read", async () => {
			const remoteState = idleRemote();

			await remoteState.pull("/repo", { strategy: "ff", done: "Pulled" });

			expect(host.sent("git_pull")).toEqual([
				{ path: "/repo", strategy: "ff" },
			]);
			expect(remoteState.notice).toBeNull();
			expect(toasts.items).toMatchObject([
				{ kind: "success", message: "Pulled" },
			]);
		});

		it("says a pull that found no new commits is up to date", async () => {
			host.seedResponse("git_pull", aPull({ outcome: UP_TO_DATE }));
			const remoteState = idleRemote();

			await remoteState.pull("/repo", { strategy: "ff", done: "Pulled" });

			expect(remoteState.notice).toBeNull();
			expect(toasts.items).toMatchObject([
				{ kind: "success", message: "Already up to date" },
			]);
		});

		it("shows what the pull's fetch did", async () => {
			const fetched = aFetchReport("changed");
			host.seedResponse("git_pull", aPull({ fetched }));
			const remoteState = idleRemote();

			await remoteState.pull("/repo");

			expect(remoteState.autofetch).toEqual(fetched);
		});

		it("leaves a pull that stopped to read, with no toast that passes", async () => {
			const stopped = aPull({ outcome: aStopOf("merge") });
			host.seedResponse("git_pull", stopped);
			const remoteState = idleRemote();

			await remoteState.pull("/repo");

			expect(remoteState.notice).toEqual({ kind: "pulled", pulled: stopped });
			expect(toasts.items).toEqual([]);
		});

		it("leaves a pull that landed beside a kept copy to read", async () => {
			const landed = aPull({
				safety_copy: { kind: "kept", name: "Trunk: changes before pull" },
			});
			host.seedResponse("git_pull", landed);
			const remoteState = idleRemote();

			await remoteState.pull("/repo");

			expect(remoteState.notice).toEqual({ kind: "pulled", pulled: landed });
			expect(toasts.items).toEqual([]);
		});

		it("names the repository of a pull that stopped after its tab closed", async () => {
			host.seedResponse("git_pull", aPull({ outcome: aStopOf("rebase") }));
			const remoteState = idleRemote();
			remoteState.tabClosed("trunk");

			await remoteState.pull("/repo");

			expect(toasts.items).toMatchObject([
				{
					kind: "error",
					message:
						"The pull from trunk stopped after its tab closed. Pulled with rebase and stopped on a conflict. Resolve the conflicted files, then continue the rebase.",
				},
			]);
		});

		it("says a pull finished where it kept a copy after its tab closed", async () => {
			const safetyCopy = {
				kind: "kept",
				name: "Trunk: changes before pull",
			} as const;
			host.seedResponse("git_pull", aPull({ safety_copy: safetyCopy }));
			const remoteState = idleRemote();
			remoteState.tabClosed("trunk");

			await remoteState.pull("/repo");

			expect(toasts.items).toMatchObject([
				{
					kind: "error",
					message:
						"The pull from trunk finished after its tab closed. Trunk also kept a copy of your changes from before the pull in the stash, named “Trunk: changes before pull”.",
				},
			]);
		});

		it("reports a failed pull as a pull", async () => {
			host.refuses("git_pull", REJECTED);
			const remoteState = idleRemote();

			await remoteState.pull("/repo");

			expect(remoteState.notice).toEqual(aFailureOf("pull", REJECTED));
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

			expect(remoteState.notice).toEqual(aFailureOf("push", REJECTED));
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
