import { setImmediate } from "node:timers/promises";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { startAppServices } from "./app-services.js";

describe("startAppServices", () => {
	let host: RepositoryReadHost;
	let logged: unknown[];
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		logged = [];
		vi.spyOn(console, "info").mockImplementation((line) => logged.push(line));
	});
	afterEach(() => {
		vi.unstubAllEnvs();
		vi.restoreAllMocks();
	});

	it("logs where perf samples land when VITE_PERF is enabled", async () => {
		vi.stubEnv("VITE_PERF", "1");
		host.seedResponse("perf_reset", "/tmp/trunk-perf/samples.jsonl");

		const stop = startAppServices();
		await vi.waitFor(() =>
			expect(logged).toEqual(["perf samples: /tmp/trunk-perf/samples.jsonl"]),
		);

		stop();
	});

	it("stays silent when VITE_PERF is unset", async () => {
		const stop = startAppServices();
		await setImmediate();

		expect([logged, host.commands]).toEqual([[], []]);
		stop();
	});
});
