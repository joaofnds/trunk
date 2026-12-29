import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { perfLinesWritten } from "../__tests__/helpers/perf-lines.js";
import { replaceUntilTestEnds } from "../__tests__/helpers/replace-until-test-ends.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { disablePerf, record } from "./perf.js";
import { startPerfSession } from "./perf-session.js";

describe(startPerfSession, () => {
	let host: RepositoryReadHost;
	let clock: FakeScheduler;
	beforeEach(async () => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("perf_reset", "/tmp/trunk-perf/samples.jsonl");
		host.accepts("perf_append");
		replaceUntilTestEnds(console, "info", () => {});
		vi.stubEnv("VITE_PERF", "1");

		clock = new FakeScheduler();
		await startPerfSession(clock);
	});
	afterEach(() => {
		disablePerf();
		vi.unstubAllEnvs();
	});

	it("writes what was measured every two seconds", () => {
		record("open-diff", 12);
		clock.advanceBy(2_000);
		record("open-diff", 30);
		clock.advanceBy(2_000);

		expect(perfLinesWritten(host)).toEqual([
			expect.arrayContaining([
				expect.objectContaining({ name: "open-diff", ms: 12 }),
			]),
			expect.arrayContaining([
				expect.objectContaining({ name: "open-diff", ms: 30 }),
			]),
		]);
	});

	it("reports how long a stall kept the page from drawing", () => {
		clock.stall(150);
		clock.advanceBy(2_000);

		expect(perfLinesWritten(host)[0]).toContainEqual(
			expect.objectContaining({ name: "idle", kind: "frame-gap", ms: 150 }),
		);
	});
});
