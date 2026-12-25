import { waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { CLEAN } from "./__tests__/helpers/dirty-counts.js";
import { StartupHarness } from "./__tests__/helpers/startup-harness.js";
import { REPO_CHANGE_DELAY_MS } from "./lib/coalesced-task.js";
import type { DirtyCounts } from "./lib/command-replies.js";

const ONE_UNSTAGED: DirtyCounts = { ...CLEAN, unstaged: 1, modified: 1 };
const ONE_CONFLICT: DirtyCounts = { ...CLEAN, conflicted: 1 };
const FIRST_CHANGED = { repo: "/first", paths: ["file.txt"] };

describe("the dirty badge of a tab that has not been shown", () => {
	let app: StartupHarness;

	beforeEach(async () => {
		app = StartupHarness.withThreeTabs();
		await app.launch();
	});

	afterEach(() => {
		app.teardown();
	});

	it.each([
		{ change: "an unstaged file", counts: ONE_UNSTAGED },
		{ change: "a conflict", counts: ONE_CONFLICT },
	])("shows for $change once the repository opens", async ({ counts }) => {
		app.host.seedResponse("get_dirty_counts", counts);

		await app.prepareNextRepository();

		expect(app.dirty("first")).toBe(true);
	});

	it("goes when a change leaves the repository clean", async () => {
		app.host.seedResponse("get_dirty_counts", ONE_UNSTAGED);
		await app.prepareNextRepository();
		app.host.seedResponse("get_dirty_counts", CLEAN);

		await app.host.emitRepoChanged(FIRST_CHANGED);
		app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
		await app.settle();

		expect(app.dirty("first")).toBe(false);
	});

	it("counts changes without reading the history", async () => {
		await app.prepareNextRepository();

		await app.host.emitRepoChanged(FIRST_CHANGED);
		app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
		await app.settle();

		expect(app.paths("get_commit_graph")).toEqual(["/active"]);
	});

	it("follows a finished command without waiting for the delay between counts", async () => {
		await app.prepareNextRepository();
		app.host.seedResponse("get_dirty_counts", ONE_UNSTAGED);

		await app.host.emitRepoChanged({
			...FIRST_CHANGED,
			command_completed: true,
		});

		await waitFor(() => expect(app.dirty("first")).toBe(true));
	});

	it("ignores a count that finishes after the tab is shown", async () => {
		const count = app.host.holdNextReply("get_dirty_counts");
		await app.prepareNextRepository();
		await count.entered;
		await app.activate("first");
		await waitFor(() =>
			expect(app.paths("get_commit_graph")).toContain("/first"),
		);
		await app.settle();

		count.release(ONE_UNSTAGED);
		await app.settle();

		expect(app.dirty("first")).toBe(false);
	});

	describe("while a count is still running", () => {
		let countsBefore: number;
		let finishCount: () => void;

		beforeEach(async () => {
			await app.prepareNextRepository();
			await app.prepareNextRepository();
			countsBefore = app.host.count("get_dirty_counts");
			const count = app.host.holdNextReply("get_dirty_counts");
			finishCount = () => count.release(CLEAN);
			await app.host.emitRepoChanged(FIRST_CHANGED);
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await count.entered;
			app.host.seedResponse("get_dirty_counts", ONE_UNSTAGED);
		});

		it("counts once more for every change made meanwhile", async () => {
			await app.host.emitRepoChanged(FIRST_CHANGED);
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await app.host.emitRepoChanged(FIRST_CHANGED);
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);

			finishCount();
			await app.settle();
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await waitFor(() => expect(app.dirty("first")).toBe(true));

			expect(app.host.count("get_dirty_counts")).toBe(countsBefore + 2);
		});

		it("counts again for a finished command as soon as the count ends", async () => {
			await app.host.emitRepoChanged({
				...FIRST_CHANGED,
				command_completed: true,
			});

			finishCount();
			await waitFor(() => expect(app.dirty("first")).toBe(true));

			expect(app.host.count("get_dirty_counts")).toBe(countsBefore + 2);
		});
	});
});
