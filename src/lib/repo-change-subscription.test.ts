import { beforeEach, describe, expect, it, vi } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { replaceUntilTestEnds } from "../__tests__/helpers/replace-until-test-ends.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { CoalescedTask } from "./coalesced-task.js";
import type { WhatChanged } from "./event-payloads.js";
import { subscribeToRepoChanges } from "./repo-change-subscription.js";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(subscribeToRepoChanges, () => {
	it.each<WhatChanged>([
		{ kind: "unscoped" },
		{ kind: "files", paths: ["src/a.ts", "src/b.ts"] },
		{ kind: "refs", revision: 3, worktree_context_changed: false },
		{ kind: "refs", revision: 3, worktree_context_changed: true },
		{ kind: "command", revision: 2 },
		{ kind: "server_replaced" },
	])("delivers %j", async (change) => {
		const seen: WhatChanged[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			includeRefs: true,
			invalidate: (change) => seen.push(change),
		});

		await host.emitRepoChanged("/repo", change);

		expect(seen).toEqual([change]);
		dispose();
	});

	it("refreshes a completed command before the watcher deadline", async () => {
		const scheduler = new FakeScheduler();
		let status = "staged";
		const refresh = new CoalescedTask(scheduler, async () => {
			status = "clean";
		});
		const dispose = subscribeToRepoChanges("/repo", refresh);

		await host.emitRepoChanged("/repo", { kind: "command", revision: null });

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

		await host.emitRepoChanged("/repo", { kind: "command", revision: null });
		busy.resolve();
		await active;

		expect(scheduler.time).toBe(0);
		expect(reads).toBe(2);
		dispose();
		refresh.dispose();
	});

	it("filters foreign repositories and ref-only events for file subscribers", async () => {
		const seen: WhatChanged[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: (change) => seen.push(change),
		});

		await host.emitRepoChanged("/other");
		await host.emitRepoChanged("/repo", {
			kind: "refs",
			revision: 3,
			worktree_context_changed: false,
		});
		await host.emitRepoChanged("/repo");

		expect(seen).toEqual([{ kind: "unscoped" }]);
		dispose();
	});

	it("ignores delivery after disposal even before registration finishes", async () => {
		const registration = host.holdNextReply("plugin:event|listen");
		const seen: WhatChanged[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: (change) => seen.push(change),
		});
		await registration.entered;

		dispose();
		registration.release(1);
		await host.emitRepoChanged("/repo");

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
		replaceUntilTestEnds(console, "error", () => {});
		const registration = host.holdNextReply("plugin:event|listen");
		const reports: string[] = [];
		const dispose = subscribeToRepoChanges("/repo", {
			invalidate: () => {},
			listenerSettled: () => reports.push("settled"),
		});
		await registration.entered;

		registration.reject("listener denied");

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
