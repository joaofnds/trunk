import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../tests/app/fakes/scheduler.js";
import { Signal } from "./drive-signal.js";

describe(Signal, () => {
	let clock: FakeScheduler;
	let signal: Signal;
	beforeEach(() => {
		clock = new FakeScheduler();
		signal = new Signal({ scheduler: clock, deadlineMs: 1_000 });
	});

	it("lets every wait go at the release", async () => {
		const waits = Promise.all([signal.next("menu"), signal.next("menu")]);

		signal.release();

		await expect(waits).resolves.toEqual([undefined, undefined]);
	});

	it("names what it waited for once the deadline passes", async () => {
		const waiting = signal.next("context menu");

		clock.advanceBy(1_000);

		await expect(waiting).rejects.toThrow("no context menu showed in 1000ms");
	});

	it("leaves no timer behind once released", async () => {
		const waiting = signal.next("menu");

		signal.release();
		await waiting;

		expect(clock.pending).toBe(0);
	});

	it("lets a later release pass a wait that timed out", async () => {
		const timedOut = signal.next("menu").catch(() => "timed out");
		clock.advanceBy(1_000);
		const waiting = signal.next("menu");

		signal.release();

		await expect(Promise.all([timedOut, waiting])).resolves.toEqual([
			"timed out",
			undefined,
		]);
	});
});
