import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { type CommandName, safeInvoke } from "./invoke.js";
import { disablePerf, enablePerf, flushPerf, type PerfSink } from "./perf.js";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

/** Has `command` fail with whatever the backend sent, a well-formed error or
 *  not. */
function refuse(command: CommandName, sent: unknown) {
	host.answers(command, () => {
		throw sent;
	});
}

describe("safeInvoke", () => {
	it("preserves a structured native admission error", async () => {
		refuse("stage_all", {
			code: "update_busy",
			message: "Trunk is busy or preparing an update",
		});
		await expect(safeInvoke("stage_all", { path: "/repo" })).rejects.toEqual({
			code: "update_busy",
			message: "Trunk is busy or preparing an update",
		});
	});
	it("returns resolved value on success", async () => {
		host.seedResponse("list_refs", { data: 42 });
		const result = await safeInvoke("list_refs", { path: "/repo" });
		expect(result).toEqual({ data: 42 });
	});

	it("parses JSON error string into TrunkError", async () => {
		refuse("list_refs", '{"code":"conflict","message":"merge conflict"}');
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual({
			code: "conflict",
			message: "merge conflict",
		});
	});

	it("wraps non-JSON string error with unknown_error code", async () => {
		refuse("list_refs", "raw error text");
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual({
			code: "unknown_error",
			message: "raw error text",
		});
	});

	it("wraps non-string error with unknown_error code and generic message", async () => {
		refuse("list_refs", { weird: true });
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual({
			code: "unknown_error",
			message: "An unexpected error occurred",
		});
	});

	it("wraps a JSON error missing its code with unknown_error", async () => {
		refuse("list_refs", '{"message":"no code here"}');
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual({
			code: "unknown_error",
			message: '{"message":"no code here"}',
		});
	});

	it("wraps a JSON error whose code is not a string with unknown_error", async () => {
		refuse("list_refs", '{"code":404,"message":"nope"}');
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual({
			code: "unknown_error",
			message: '{"code":404,"message":"nope"}',
		});
	});

	it("wraps a JSON null error with unknown_error", async () => {
		refuse("list_refs", "null");
		await expect(safeInvoke("list_refs", { path: "/repo" })).rejects.toEqual({
			code: "unknown_error",
			message: "null",
		});
	});

	it("passes command name and args to invoke", async () => {
		host.seedResponse("list_refs", "ok");
		await safeInvoke("list_refs", { path: "/repo" });
		expect(host.sent("list_refs")).toEqual([{ path: "/repo" }]);
	});
});

class FakeSink implements PerfSink {
	readonly lines: string[] = [];

	async write(lines: string[]): Promise<void> {
		this.lines.push(...lines);
	}

	names(): string[] {
		return this.lines.map((line) => JSON.parse(line).name);
	}
}

describe("safeInvoke instrumentation", () => {
	afterEach(disablePerf);

	it("times every command under its own name, with no edit at the call site", async () => {
		const sink = new FakeSink();
		enablePerf({ sink, frames: false });
		host.accepts("commit_stat");

		await safeInvoke("commit_stat", { path: "/repo", oid: "abc" });
		await flushPerf();

		expect(sink.names()).toEqual(["invoke:commit_stat"]);
	});

	it("times a command that failed, so a slow error is not invisible", async () => {
		const sink = new FakeSink();
		enablePerf({ sink, frames: false });
		refuse("commit_stat", "boom");

		await expect(
			safeInvoke("commit_stat", { path: "/repo", oid: "abc" }),
		).rejects.toBeTruthy();
		await flushPerf();

		expect(sink.names()).toEqual(["invoke:commit_stat"]);
	});

	it("records nothing while instrumentation is off", async () => {
		const sink = new FakeSink();
		host.accepts("commit_stat");

		await safeInvoke("commit_stat", { path: "/repo", oid: "abc" });
		await flushPerf();

		expect(sink.lines.length).toBe(0);
	});
});
