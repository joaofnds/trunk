import { describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import {
	failedForNoConnection,
	MachineConnections,
	rejectedAsNotConnected,
} from "./machine-connections.svelte.js";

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
		});
	});
	async function advance(ms: number) {
		clock.advanceBy(ms);
		await Promise.resolve();
		await Promise.resolve();
	}
	function loseDelta() {
		connections.heard({
			machine: "delta",
			connected: false,
			reason: COULD_NOT_BE_REACHED,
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
		});
	});

	it("tries again after a second, then waits twice as long each time, up to thirty seconds", async () => {
		const { triedAt, advance, loseDelta } = fixture();
		loseDelta();

		for (const wait of [1, 2, 4, 8, 16, 30, 30]) await advance(wait * 1000);

		expect(triedAt).toEqual([1, 3, 7, 15, 31, 61, 91].map((s) => s * 1000));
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

			connections.heard({ machine: "delta", connected: true, reason: null });
			await advance(60_000);

			expect(connections.notConnected("delta")).toBeNull();
			expect(triedAt).toEqual([]);
		});

		it("makes no try when asked to", () => {
			const { connections, triedAt, loseDelta } = fixture();
			loseDelta();
			connections.heard({ machine: "delta", connected: true, reason: null });

			connections.retry("delta");

			expect(triedAt).toEqual([]);
		});

		it("keeps waiting longer when it is lost again before thirty seconds", async () => {
			const { connections, clock, triedAt, advance, loseDelta } = fixture();
			loseDelta();
			await advance(1000);
			await advance(2000);
			connections.heard({ machine: "delta", connected: true, reason: null });
			await advance(29_999);
			const lostAgainAt = clock.time;

			loseDelta();
			await advance(8000);

			expect(triedAt.at(-1)).toBe(lostAgainAt + 8000);
		});

		it("keeps waiting longer for as long as it then stays lost", async () => {
			const { connections, clock, triedAt, advance, loseDelta } = fixture();
			loseDelta();
			await advance(1000);
			connections.heard({ machine: "delta", connected: true, reason: null });
			const lostAgainAt = clock.time;
			loseDelta();

			for (const wait of [4, 8, 16, 30, 30]) await advance(wait * 1000);

			expect(triedAt.slice(1)).toEqual(
				[4, 12, 28, 58, 88].map((s) => lostAgainAt + s * 1000),
			);
		});

		it("waits a second again when it is lost after staying connected thirty seconds", async () => {
			const { connections, clock, triedAt, advance, loseDelta } = fixture();
			loseDelta();
			await advance(1000);
			await advance(2000);
			connections.heard({ machine: "delta", connected: true, reason: null });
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

describe("rejectedAsNotConnected", () => {
	it("is true of a command rejected because its machine is not connected", () => {
		const rejection = {
			code: "machine_not_connected",
			message: "Not connected to delta.",
		};

		expect(rejectedAsNotConnected(rejection)).toBe(true);
	});

	it("is false of a command whose connection ended before it answered", () => {
		const rejection = {
			code: "connection_ended",
			message: "The connection to delta ended before it answered.",
		};

		expect(rejectedAsNotConnected(rejection)).toBe(false);
	});

	it("is false of a rejection that carries no code", () => {
		expect(rejectedAsNotConnected("Not connected to delta.")).toBe(false);
	});
});
