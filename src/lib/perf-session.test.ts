import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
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
		vi.spyOn(console, "info").mockReturnValue();
		vi.stubEnv("VITE_PERF", "1");

		clock = new FakeScheduler();
		await startPerfSession(clock);
	});
	afterEach(() => {
		disablePerf();
		vi.unstubAllEnvs();
		vi.restoreAllMocks();
	});

	const written = () =>
		host
			.sent("perf_append")
			.map(({ lines }) => (lines as string[]).map((line) => JSON.parse(line)));

	it("writes what was measured every two seconds", () => {
		record("open-diff", 12);
		clock.advanceBy(2_000);
		record("open-diff", 30);
		clock.advanceBy(2_000);

		expect(written()).toEqual([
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

		expect(written()[0]).toContainEqual(
			expect.objectContaining({ name: "idle", kind: "frame-gap", ms: 150 }),
		);
	});
});
