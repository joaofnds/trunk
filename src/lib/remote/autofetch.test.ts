import { describe, expect, it } from "vitest";
import {
	MINUTE_MS,
	ScheduledChecks,
} from "../../__tests__/helpers/remote/scheduled-checks.js";
import { AutofetchScheduler } from "./autofetch.js";

const CHECKS_OFF = 0;

describe(AutofetchScheduler, () => {
	it.each([
		{ when: "before the tabs open", interval: MINUTE_MS, loadAfterMs: 0 },
		{ when: "after they are restored", interval: 0, loadAfterMs: 15_000 },
	])(
		"spreads the first checks over one interval when it loads $when",
		async ({ interval, loadAfterMs }) => {
			const checks = new ScheduledChecks(interval);
			checks.change({ paths: ["a", "b", "c", "d", "e"], activePath: "e" });
			checks.clock.advanceBy(loadAfterMs);
			checks.scheduler.setInterval(MINUTE_MS);

			const starts = await checks.startNext(5);

			expect(starts).toEqual([
				{ path: "a", afterMs: 12_000 },
				{ path: "b", afterMs: 24_000 },
				{ path: "c", afterMs: 36_000 },
				{ path: "d", afterMs: 48_000 },
				{ path: "e", afterMs: 60_000 },
			]);
		},
	);

	it("waits on one timer for all the open tabs", () => {
		const checks = new ScheduledChecks(MINUTE_MS);

		checks.change({ paths: ["a", "b", "c"], activePath: "c" });

		expect(checks.clock.pending).toBe(1);
	});

	it("waits a whole interval from the end of a check", async () => {
		const checks = new ScheduledChecks(MINUTE_MS);
		checks.change({ paths: ["a"], activePath: "a" });
		checks.clock.advanceBy(MINUTE_MS);
		checks.clock.advanceBy(5_000);
		await checks.finish();

		const starts = await checks.startNext(1);

		expect(starts).toEqual([{ path: "a", afterMs: MINUTE_MS }]);
	});

	it("checks a reopened tab on time when its closed session's check ends late", async () => {
		const checks = new ScheduledChecks(MINUTE_MS);
		checks.change({ paths: ["a"], activePath: "a" });
		checks.clock.advanceBy(MINUTE_MS);
		checks.change({ paths: [] });
		checks.change({ paths: ["a"] });
		checks.clock.advanceBy(MINUTE_MS);
		await checks.finish();

		const starts = await checks.startNext(1);

		expect(starts).toEqual([{ path: "a", afterMs: 0 }]);
	});

	describe("while a check runs", () => {
		it("starts no other that falls due", () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({ paths: ["a", "b", "c"], activePath: "c" });
			checks.clock.advanceBy(20_000);

			checks.clock.advanceBy(3 * MINUTE_MS);

			expect(checks.fetches.started).toEqual(["a"]);
		});

		it("leaves the others to start once it ends, the oldest first", async () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({ paths: ["a", "b", "c"], activePath: "c" });
			checks.clock.advanceBy(20_000);
			checks.clock.advanceBy(3 * MINUTE_MS);
			await checks.finish();

			const starts = await checks.startNext(2);

			expect(starts).toEqual([
				{ path: "b", afterMs: 0 },
				{ path: "c", afterMs: 0 },
			]);
		});
	});

	describe("when several tabs are due", () => {
		it("checks the one in view first", async () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({
				paths: ["a", "b", "c"],
				activePath: "c",
				focused: false,
			});
			checks.clock.advanceBy(MINUTE_MS);
			checks.change({ focused: true });

			const starts = await checks.startNext(1);

			expect(starts).toEqual([{ path: "c", afterMs: 0 }]);
		});

		it("checks one that has waited an interval before the one in view", async () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({
				paths: ["a", "b", "c"],
				activePath: "c",
				focused: false,
			});
			checks.clock.advanceBy(MINUTE_MS);
			checks.change({ focused: true });
			checks.clock.advanceBy(0);
			checks.clock.advanceBy(20_000);
			checks.change({ activePath: "b" });
			await checks.finish();

			const starts = await checks.startNext(2);

			expect(starts).toEqual([
				{ path: "a", afterMs: 0 },
				{ path: "b", afterMs: 0 },
			]);
		});
	});

	describe("while the window is in the background", () => {
		it("drops the deadline it was waiting for", () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({ paths: ["a"], activePath: "a" });

			checks.change({ focused: false });

			expect(checks.clock.pending).toBe(0);
		});

		it("checks each overdue tab once when the window is back", async () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({ paths: ["a", "b"], activePath: "b", focused: false });
			checks.clock.advanceBy(3 * MINUTE_MS);
			checks.change({ focused: true });

			const starts = await checks.startNext(3);

			expect(starts).toEqual([
				{ path: "a", afterMs: 0 },
				{ path: "b", afterMs: 0 },
				{ path: "b", afterMs: MINUTE_MS },
			]);
		});
	});

	describe("while the user's own remote work runs", () => {
		it("starts no check", () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({ paths: ["a"], activePath: "a", manualBusy: true });

			checks.clock.advanceBy(MINUTE_MS);

			expect(checks.fetches.started).toEqual([]);
		});

		it("counts it as the tab's check, and waits an interval from it", async () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({ paths: ["a"], activePath: "a", manualBusy: true });
			checks.clock.advanceBy(MINUTE_MS);
			checks.scheduler.checked("a");
			checks.change({ manualBusy: false });

			const starts = await checks.startNext(1);

			expect(starts).toEqual([{ path: "a", afterMs: MINUTE_MS }]);
		});
	});

	describe("when checks are turned off", () => {
		it("drops the deadline it was waiting for", () => {
			const checks = new ScheduledChecks(MINUTE_MS);
			checks.change({ paths: ["a"], activePath: "a" });

			checks.scheduler.setInterval(CHECKS_OFF);

			expect(checks.clock.pending).toBe(0);
		});
	});
});
