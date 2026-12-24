import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { HeldRuns } from "../__tests__/helpers/held-runs.js";
import { CoalescedTask, REPO_CHANGE_DELAY_MS } from "./coalesced-task.js";

describe(CoalescedTask, () => {
	let scheduler: FakeScheduler;
	let runs: HeldRuns;
	let errors: unknown[];
	let task: CoalescedTask;

	beforeEach(() => {
		scheduler = new FakeScheduler();
		runs = new HeldRuns(scheduler);
		errors = [];
		task = new CoalescedTask(scheduler, runs.work, (error) =>
			errors.push(error),
		);
	});

	describe("invalidate", () => {
		it("starts an idle task's work at once", () => {
			task.invalidate();

			expect(runs.startedAt).toEqual([0]);
		});

		it("runs once for one invalidation", async () => {
			task.invalidate();
			await runs.finish();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0]);
		});

		it("keeps the deadline after a run while invalidations continue", async () => {
			task.invalidate();
			await runs.finish();

			scheduler.advanceBy(150);
			task.invalidate();
			scheduler.advanceBy(49);
			task.invalidate();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0, REPO_CHANGE_DELAY_MS]);
		});

		it("runs again at each deadline while invalidations continue", async () => {
			task.invalidate();
			await runs.finish();
			task.invalidate();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await runs.finish();
			task.invalidate();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([
				0,
				REPO_CHANGE_DELAY_MS,
				2 * REPO_CHANGE_DELAY_MS,
			]);
		});

		it("admits one catch-up run, the delay after a long run finishes", async () => {
			task.invalidate();
			scheduler.advanceBy(500);
			task.invalidate();
			task.invalidate();

			await runs.finish();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await runs.finish();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0, 500 + REPO_CHANGE_DELAY_MS]);
		});
	});

	describe("request", () => {
		it("starts at once, without waiting out the delay after a run", async () => {
			task.request();
			await runs.finish();
			scheduler.advanceBy(50);

			task.request();

			expect(runs.startedAt).toEqual([0, 50]);
		});

		it("takes the place of a run that waits for its deadline", async () => {
			task.invalidate();
			await runs.finish();
			task.invalidate();
			scheduler.advanceBy(50);

			task.request();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0, 50]);
		});

		it("admits one catch-up run for the requests made during a run", async () => {
			task.request();
			task.request();
			task.request();

			await runs.finish();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await runs.finish();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0, REPO_CHANGE_DELAY_MS]);
		});
	});

	describe("run", () => {
		it("starts as soon as active work finishes", async () => {
			task.invalidate();
			void task.run();
			scheduler.advanceBy(50);

			await runs.finish();

			expect(runs.startedAt).toEqual([0, 50]);
		});

		it("finishes with the run that started after it was asked for", async () => {
			const finished: string[] = [];
			void task.run().then(() => finished.push("first"));
			void task.run().then(() => finished.push("second"));

			await runs.finish();
			expect(finished).toEqual(["first"]);

			await runs.finish();
			expect(finished).toEqual(["first", "second"]);
		});

		it("rejects with the failure of its work", async () => {
			const failure = new Error("read failed");
			const refused = expect(task.run()).rejects.toBe(failure);

			await runs.fail(failure);

			await refused;
		});
	});

	describe("when the work fails", () => {
		const failure = new Error("read failed");

		it("reports the failure nobody waits for", async () => {
			task.invalidate();

			await runs.fail(failure);

			expect(errors).toEqual([failure]);
		});

		it("still catches up", async () => {
			task.invalidate();
			task.invalidate();

			await runs.fail(failure);
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0, REPO_CHANGE_DELAY_MS]);
		});
	});

	describe("dispose", () => {
		it("drops a run that waits for its deadline", async () => {
			task.invalidate();
			await runs.finish();
			task.invalidate();

			task.dispose();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0]);
		});

		it("drops the catch-up run of active work", async () => {
			task.invalidate();
			task.invalidate();

			task.dispose();
			await runs.finish();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(runs.startedAt).toEqual([0]);
		});

		it("releases those who wait for a run", async () => {
			const active = task.run();
			const next = task.run();

			task.dispose();

			await expect(Promise.all([active, next])).resolves.toEqual([
				undefined,
				undefined,
			]);
		});

		it("starts nothing asked for afterwards", async () => {
			task.dispose();

			await task.run();
			task.request();
			task.invalidate();

			expect(runs.startedAt).toEqual([]);
		});

		it("reports no failure of the work it left behind", async () => {
			task.invalidate();
			task.dispose();

			await runs.fail(new Error("read failed"));

			expect(errors).toEqual([]);
		});
	});
});
