import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { aRepoChange } from "../__tests__/helpers/repo-change.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { CoalescedTask } from "./coalesced-task.js";
import type { RepoChanged } from "./event-payloads.js";
import { subscribeToRepoChanges } from "./repo-change-subscription.js";

let host: RepositoryReadHost;
beforeEach(() => {
	host = new RepositoryReadHost();
	host.install();
});
afterEach(() => {
	host.dispose();
	vi.restoreAllMocks();
});

describe("subscribeToRepoChanges", () => {
	it.each([
		aRepoChange({ repo: "/repo", paths: ["src/a.ts", "src/b.ts"] }),
		aRepoChange({ repo: "/repo", graph_revision: 2 }),
		aRepoChange({ repo: "/repo", refs_only: true, graph_revision: 3 }),
	])("delivers the complete event for %j", async (payload) => {
		const seen: RepoChanged[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			includeRefs: true,
			invalidate: (event) => seen.push(event),
		});

		await host.emitRepoChanged(payload);

		expect(seen).toEqual([payload]);
		dispose();
	});

	it("refreshes a completed command before the watcher deadline", async () => {
		const scheduler = new FakeScheduler();
		let status = "staged";
		const refresh = new CoalescedTask(scheduler, async () => {
			status = "clean";
		});
		const dispose = subscribeToRepoChanges("/repo", refresh);

		await host.emitRepoChanged({
			repo: "/repo",
			paths: [],
			command_completed: true,
		});

		expect(scheduler.time).toBe(0);
		expect(status).toBe("clean");
		dispose();
		refresh.dispose();
	});

	it("runs a completed command after a busy read without advancing time", async () => {
		const scheduler = new FakeScheduler();
		const busy = Promise.withResolvers<void>();
		let reads = 0;
		const refresh = new CoalescedTask(scheduler, () => {
			reads += 1;
			return busy.promise;
		});
		const dispose = subscribeToRepoChanges("/repo", refresh);
		const active = refresh.run();

		await host.emitRepoChanged({
			repo: "/repo",
			paths: [],
			command_completed: true,
		});
		busy.resolve();
		await active;

		expect(scheduler.time).toBe(0);
		expect(reads).toBe(2);
		dispose();
		refresh.dispose();
	});

	it("filters foreign repositories and ref-only events for file subscribers", async () => {
		const seen: RepoChanged[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: (event) => seen.push(event),
		});

		await host.emitRepoChanged({ repo: "/other", paths: [] });
		await host.emitRepoChanged({
			repo: "/repo",
			paths: [],
			refs_only: true,
			graph_revision: 3,
		});
		await host.emitRepoChanged({ repo: "/repo", paths: [] });

		expect(seen).toEqual([aRepoChange({ repo: "/repo" })]);
		dispose();
	});

	it("ignores delivery after disposal even before registration finishes", async () => {
		const registration = host.holdNextReply("plugin:event|listen");
		const seen: RepoChanged[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: (event) => seen.push(event),
		});
		await registration.entered;

		dispose();
		registration.release(1);
		await host.emitRepoChanged({ repo: "/repo", paths: [] });

		expect(seen).toEqual([]);
		expect(host.count("plugin:event|unlisten")).toBe(1);
	});

	it("reports the listener settled once its registration finishes", async () => {
		const registration = host.holdNextReply("plugin:event|listen");
		const reports: string[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: () => {},
			listenerSettled: () => reports.push("settled"),
		});
		await registration.entered;
		const beforeRegistration = Array.from(reports);

		registration.release(1);

		expect(beforeRegistration).toEqual([]);
		await vi.waitFor(() => expect(reports).toEqual(["settled"]));
		dispose();
	});

	it("reports the listener settled when its registration fails", async () => {
		vi.spyOn(console, "error").mockImplementation(() => {});
		const registration = host.holdNextReply("plugin:event|listen");
		const reports: string[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: () => {},
			listenerSettled: () => reports.push("settled"),
		});
		await registration.entered;

		registration.reject({ code: "unknown_error", message: "listener denied" });

		await vi.waitFor(() => expect(reports).toEqual(["settled"]));
		dispose();
	});

	it("never reports the listener settled when disposed before its registration finishes", async () => {
		const registration = host.holdNextReply("plugin:event|listen");
		const reports: string[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: () => {},
			listenerSettled: () => reports.push("settled"),
		});
		await registration.entered;

		dispose();
		registration.release(1);

		await vi.waitFor(() => expect(host.count("plugin:event|unlisten")).toBe(1));
		expect(reports).toEqual([]);
	});
});
