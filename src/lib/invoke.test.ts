import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { FakePerfSink } from "../__tests__/helpers/fake-perf-sink.js";
import { refuseWith } from "../__tests__/helpers/refused-command.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { safeInvoke } from "./invoke.js";
import { disablePerf, enablePerf, flushPerf } from "./perf.js";
import { TrunkError } from "./trunk-error.js";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(safeInvoke, () => {
	it("preserves a structured native admission error", async () => {
		refuseWith(host, "stage_all", {
			code: "update_busy",
			message: "Trunk is busy or preparing an update",
		});
		await expect(safeInvoke("stage_all", { path: "/repo" })).rejects.toEqual(
			new TrunkError({
				code: "update_busy",
				message: "Trunk is busy or preparing an update",
				repositoryPath: "/repo",
			}),
		);
	});
	it("returns resolved value on success", async () => {
		host.seedResponse("head_oid", "abc123");
		const result = await safeInvoke("head_oid", { path: "/repo" });
		expect(result).toBe("abc123");
	});

	it("parses JSON error string into TrunkError", async () => {
		refuseWith(
			host,
			"list_refs",
			'{"code":"git_conflict","message":"merge conflict"}',
		);
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual(
			new TrunkError({
				code: "git_conflict",
				message: "merge conflict",
				repositoryPath: "/repo",
			}),
		);
	});

	it("names no repository for a refused command that is for none", async () => {
		refuseWith(host, "sharing_state", {
			code: "io_error",
			message: "disk full",
		});

		await expect(safeInvoke("sharing_state")).rejects.toHaveProperty(
			"repository",
			null,
		);
	});

	it("wraps non-JSON string error with unknown_error code", async () => {
		refuseWith(host, "list_refs", "raw error text");
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual(
			new TrunkError({
				code: "unknown_error",
				message: "raw error text",
				repositoryPath: "/repo",
			}),
		);
	});

	it("wraps non-string error with unknown_error code and generic message", async () => {
		refuseWith(host, "list_refs", { weird: true });
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual(
			new TrunkError({
				code: "unknown_error",
				message: "An unexpected error occurred",
				repositoryPath: "/repo",
			}),
		);
	});

	it("wraps a JSON error missing its code with unknown_error", async () => {
		refuseWith(host, "list_refs", '{"message":"no code here"}');
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual(
			new TrunkError({
				code: "unknown_error",
				message: '{"message":"no code here"}',
				repositoryPath: "/repo",
			}),
		);
	});

	it("wraps a JSON error whose code is not a string with unknown_error", async () => {
		refuseWith(host, "list_refs", '{"code":404,"message":"nope"}');
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual(
			new TrunkError({
				code: "unknown_error",
				message: '{"code":404,"message":"nope"}',
				repositoryPath: "/repo",
			}),
		);
	});

	it("wraps a JSON null error with unknown_error", async () => {
		refuseWith(host, "list_refs", "null");
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual(
			new TrunkError({
				code: "unknown_error",
				message: "null",
				repositoryPath: "/repo",
			}),
		);
	});

	it("passes command name and args to invoke", async () => {
		await safeInvoke("list_refs", { path: "/repo" });
		expect(host.sent("list_refs")).toEqual([{ path: "/repo" }]);
	});

	describe("instrumentation", () => {
		afterEach(disablePerf);

		it("times every command under its own name, with no edit at the call site", async () => {
			const sink = new FakePerfSink();
			enablePerf({ sink, scheduler: new FakeScheduler() });

			await safeInvoke("list_refs", { path: "/repo" });
			await flushPerf();

			expect(sink.names()).toEqual(["invoke:list_refs"]);
		});

		it("times a command that failed, so a slow error is not invisible", async () => {
			const sink = new FakePerfSink();
			enablePerf({ sink, scheduler: new FakeScheduler() });
			refuseWith(host, "list_refs", "boom");

			await expect(
				safeInvoke("list_refs", { path: "/repo" }),
			).rejects.toBeTruthy();
			await flushPerf();

			expect(sink.names()).toEqual(["invoke:list_refs"]);
		});

		it("records nothing while instrumentation is off", async () => {
			const sink = new FakePerfSink();

			await safeInvoke("list_refs", { path: "/repo" });
			await flushPerf();

			expect(sink.batches.length).toBe(0);
		});
	});
});
