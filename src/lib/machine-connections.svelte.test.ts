import { setImmediate } from "node:timers/promises";
import { flushSync } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import {
	COMMIT,
	failedForNoConnection,
	MachineConnections,
	reportWriteFailure,
	STAGING,
} from "./machine-connections.svelte.js";
import { _resetToasts, toasts } from "./toast.svelte.js";

const COULD_NOT_BE_REACHED = "it could not be reached";

/** The connections of a window whose every try at `delta` goes as `tries`
 *  says: it still does not answer, the try could not be made at all, or the try
 *  is still being made. */
function fixture(tries: "fail" | "cannot be made" | "never end" = "fail") {
	const clock = new FakeScheduler();
	const triedAt: number[] = [];
	const connections = new MachineConnections(clock, async (machine) => {
		triedAt.push(clock.time);
		if (tries === "cannot be made") throw new Error("preparing an update");
		if (tries === "never end") await new Promise(() => {});
		connections.heard({
			machine,
			connected: false,
			reason: COULD_NOT_BE_REACHED,
			needs_a_change: false,
		});
	});
	async function advance(ms: number) {
		clock.advanceBy(ms);
		await setImmediate();
	}
	function loseDelta() {
		connections.heard({
			machine: "delta",
			connected: false,
			reason: COULD_NOT_BE_REACHED,
			needs_a_change: false,
		});
	}

	return { clock, connections, triedAt, advance, loseDelta };
}

describe("MachineConnections", () => {
	it("says nothing of a machine it heard nothing about", () => {
		const { connections } = fixture();

		expect(connections.notConnected("delta")).toBeNull();
	});

	it("says a machine is not connected, with why the try failed", () => {
		const { connections, loseDelta } = fixture();

		loseDelta();

		expect(connections.notConnected("delta")).toEqual({
			reason: COULD_NOT_BE_REACHED,
			needsAChange: false,
			trying: false,
		});
	});

	it("says a machine needs a change when its try failed for one no later try mends", () => {
		const { connections } = fixture();

		connections.heard({
			machine: "delta",
			connected: false,
			reason: "Trunk's background service there stopped",
			needs_a_change: true,
		});

		expect(connections.notConnected("delta")?.needsAChange).toBe(true);
	});

	it("says a try is under way while one asked for is being made", () => {
		const { connections, loseDelta } = fixture("never end");
		loseDelta();

		connections.retry("delta");

		expect(connections.notConnected("delta")?.trying).toBe(true);
	});

	it("says nothing of a try it makes by itself, which the band would flicker with", async () => {
		const { connections, advance, loseDelta } = fixture("never end");
		loseDelta();

		await advance(1000);

		expect(connections.notConnected("delta")?.trying).toBe(false);
	});

	it("says a try is under way when asked for one while it makes one by itself", async () => {
		const { connections, advance, loseDelta } = fixture("never end");
		loseDelta();
		await advance(1000);

		connections.retry("delta");

		expect(connections.notConnected("delta")?.trying).toBe(true);
	});

	it("says no try is under way once the one asked for has failed", async () => {
		const { connections, advance, loseDelta } = fixture();
		loseDelta();

		connections.retry("delta");
		await advance(0);

		expect(connections.notConnected("delta")?.trying).toBe(false);
	});

	it("tells what reads it when a try starts", () => {
		const { connections, loseDelta } = fixture("never end");
		loseDelta();
		let trying: boolean | undefined;
		const stop = $effect.root(() => {
			$effect(() => {
				trying = connections.notConnected("delta")?.trying;
			});
		});
		flushSync();

		connections.retry("delta");
		flushSync();

		expect(trying).toBe(true);
		stop();
	});

	it("tries again after a second, then waits twice as long each time, up to five seconds", async () => {
		const { triedAt, advance, loseDelta } = fixture();
		loseDelta();

		for (const wait of [1, 2, 4, 5, 5]) await advance(wait * 1000);

		expect(triedAt).toEqual([1, 3, 7, 12, 17].map((s) => s * 1000));
	});

	it("makes no try before its wait is over", async () => {
		const { triedAt, advance, loseDelta } = fixture();
		loseDelta();

		await advance(999);

		expect(triedAt).toEqual([]);
	});

	it("tries at once when asked to, in place of the try it was waiting to make", async () => {
		const { connections, triedAt, advance, loseDelta } = fixture();
		loseDelta();
		await advance(400);

		connections.retry("delta");
		await advance(1000);

		expect(triedAt).toEqual([400]);
	});

	it("tries when asked to again once the try it asked for has ended", async () => {
		const { connections, triedAt, advance, loseDelta } = fixture();
		loseDelta();
		connections.retry("delta");
		await advance(0);

		connections.retry("delta");

		expect(triedAt).toEqual([0, 0]);
	});

	it("makes one try however often it is asked to while that try is being made", () => {
		const { connections, triedAt, loseDelta } = fixture("never end");
		loseDelta();

		connections.retry("delta");
		connections.retry("delta");

		expect(triedAt).toEqual([0]);
	});

	it("tries again after a try that could not be made", async () => {
		const { triedAt, advance, loseDelta } = fixture("cannot be made");
		loseDelta();

		await advance(1000);
		await advance(2000);

		expect(triedAt).toEqual([1000, 3000]);
	});

	describe("when the machine is connected again", () => {
		it("says nothing of it and makes no further try", async () => {
			const { connections, triedAt, advance, loseDelta } = fixture();
			loseDelta();

			connections.heard({
				machine: "delta",
				connected: true,
				reason: null,
				needs_a_change: false,
			});
			await advance(60_000);

			expect(connections.notConnected("delta")).toBeNull();
			expect(triedAt).toEqual([]);
		});

		it("makes no try when asked to", () => {
			const { connections, triedAt, loseDelta } = fixture();
			loseDelta();
			connections.heard({
				machine: "delta",
				connected: true,
				reason: null,
				needs_a_change: false,
			});

			connections.retry("delta");

			expect(triedAt).toEqual([]);
		});

		it("keeps waiting longer when it is lost again before thirty seconds", async () => {
			const { connections, clock, triedAt, advance, loseDelta } = fixture();
			loseDelta();
			await advance(1000);
			await advance(2000);
			connections.heard({
				machine: "delta",
				connected: true,
				reason: null,
				needs_a_change: false,
			});
			await advance(29_999);
			const lostAgainAt = clock.time;

			loseDelta();
			await advance(5000);

			expect(triedAt.at(-1)).toBe(lostAgainAt + 5000);
		});

		it("keeps waiting longer for as long as it then stays lost", async () => {
			const { connections, clock, triedAt, advance, loseDelta } = fixture();
			loseDelta();
			await advance(1000);
			connections.heard({
				machine: "delta",
				connected: true,
				reason: null,
				needs_a_change: false,
			});
			const lostAgainAt = clock.time;
			loseDelta();

			for (const wait of [4, 5, 5]) await advance(wait * 1000);

			expect(triedAt.slice(1)).toEqual(
				[4, 9, 14].map((s) => lostAgainAt + s * 1000),
			);
		});

		it("waits a second again when it is lost after staying connected thirty seconds", async () => {
			const { connections, clock, triedAt, advance, loseDelta } = fixture();
			loseDelta();
			await advance(1000);
			await advance(2000);
			connections.heard({
				machine: "delta",
				connected: true,
				reason: null,
				needs_a_change: false,
			});
			await advance(30_000);
			const lostAgainAt = clock.time;

			loseDelta();
			await advance(1000);

			expect(triedAt.at(-1)).toBe(lostAgainAt + 1000);
		});
	});

	it("makes no try once it is disposed", async () => {
		const { connections, triedAt, advance, loseDelta } = fixture();
		loseDelta();

		connections.dispose();
		await advance(60_000);

		expect(triedAt).toEqual([]);
	});
});

describe("failedForNoConnection", () => {
	it.each([
		{
			code: "machine_not_connected",
			message: "Not connected to delta.",
		},
		{
			code: "connection_ended",
			message: "The connection to delta ended before it answered.",
		},
	])("is true of a command rejected as $code", (rejection) => {
		expect(failedForNoConnection(rejection)).toBe(true);
	});

	it("is false of a command its machine rejected", () => {
		const rejection = { code: "git_bare_repo", message: "bare repository" };

		expect(failedForNoConnection(rejection)).toBe(false);
	});

	it("is false of a rejection that carries no code", () => {
		expect(failedForNoConnection("Not connected to delta.")).toBe(false);
	});
});

describe("reportWriteFailure", () => {
	const ATLAS = "tailnet://delta/home/me/atlas";
	const ENDED = {
		code: "connection_ended",
		message: "The connection to delta ended before it answered.",
	};

	beforeEach(_resetToasts);

	it("holds a write whose connection ended as unconfirmed in its repository, with no toast", () => {
		const { connections } = fixture();

		reportWriteFailure(connections, ATLAS, COMMIT, ENDED, "Commit failed");

		expect(connections.unconfirmedWrite(ATLAS)).toBe(COMMIT);
		expect(toasts.items).toEqual([]);
	});

	it("holds it for that repository alone", () => {
		const { connections } = fixture();

		reportWriteFailure(connections, ATLAS, COMMIT, ENDED, "Commit failed");

		expect(
			connections.unconfirmedWrite("tailnet://delta/home/me/beacon"),
		).toBeNull();
	});

	it("keeps it once the machine is connected again", () => {
		const { connections } = fixture();
		reportWriteFailure(connections, ATLAS, COMMIT, ENDED, "Commit failed");

		connections.heard({
			machine: "delta",
			connected: true,
			reason: null,
			needs_a_change: false,
		});

		expect(connections.unconfirmedWrite(ATLAS)).toBe(COMMIT);
	});

	it("keeps a commit's note when a later stage's connection ends too", () => {
		const { connections } = fixture();
		reportWriteFailure(connections, ATLAS, COMMIT, ENDED, "Commit failed");

		reportWriteFailure(connections, ATLAS, STAGING, ENDED, "Stage failed");

		expect(connections.unconfirmedWrite(ATLAS)).toBe(COMMIT);
	});

	it("names the commit over a stage's earlier note", () => {
		const { connections } = fixture();
		reportWriteFailure(connections, ATLAS, STAGING, ENDED, "Stage failed");

		reportWriteFailure(connections, ATLAS, COMMIT, ENDED, "Commit failed");

		expect(connections.unconfirmedWrite(ATLAS)).toBe(COMMIT);
	});

	it("lets it go once dismissed", () => {
		const { connections } = fixture();
		reportWriteFailure(connections, ATLAS, COMMIT, ENDED, "Commit failed");

		connections.dismissUnconfirmed(ATLAS);

		expect(connections.unconfirmedWrite(ATLAS)).toBeNull();
	});

	it("shows any other failure as a toast", () => {
		const { connections } = fixture();
		const refused = { code: "git_error", message: "nothing to commit" };

		reportWriteFailure(connections, ATLAS, COMMIT, refused, "Commit failed");

		expect(toasts.items.map(({ message }) => message)).toEqual([
			"nothing to commit",
		]);
		expect(connections.unconfirmedWrite(ATLAS)).toBeNull();
	});

	it("shows the toast where no connections are provided", () => {
		reportWriteFailure(undefined, ATLAS, COMMIT, ENDED, "Commit failed");

		expect(toasts.items.map(({ message }) => message)).toEqual([
			"The connection to delta ended before it answered.",
		]);
	});
});
