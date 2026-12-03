import { describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { MachineConnections } from "./machine-connections.svelte.js";

const SSH_GAVE_UP = "ssh: connect to host delta port 22: Operation timed out";

/** The connections of a window whose every try at `delta` ends as `tries` says:
 *  it still does not answer, or the try could not be made at all. */
function fixture(tries: "fail" | "cannot be made" = "fail") {
	const clock = new FakeScheduler();
	const triedAt: number[] = [];
	const connections = new MachineConnections(clock, async (machine) => {
		triedAt.push(clock.time);
		if (tries === "cannot be made") throw new Error("preparing an update");
		connections.heard({ machine, connected: false, detail: SSH_GAVE_UP });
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
			detail: SSH_GAVE_UP,
		});
	}

	return { clock, connections, triedAt, advance, loseDelta };
}

describe("MachineConnections", () => {
	it("says nothing of a machine it heard nothing about", () => {
		const { connections } = fixture();

		expect(connections.notConnected("delta")).toBeNull();
	});

	it("says a machine is not connected, with what ssh wrote", () => {
		const { connections, loseDelta } = fixture();

		loseDelta();

		expect(connections.notConnected("delta")).toEqual({
			sshWrote: SSH_GAVE_UP,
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

			connections.heard({ machine: "delta", connected: true, detail: null });
			await advance(60_000);

			expect(connections.notConnected("delta")).toBeNull();
			expect(triedAt).toEqual([]);
		});

		it("waits a second again the next time it is lost", async () => {
			const { connections, clock, triedAt, advance, loseDelta } = fixture();
			loseDelta();
			await advance(1000);
			await advance(2000);
			connections.heard({ machine: "delta", connected: true, detail: null });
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
