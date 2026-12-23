import { tick } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import { REPO_CHANGE_DELAY_MS } from "../../src/lib/coalesced-task.js";
import { keepChanging } from "./drivers/change-stream.js";
import { type RepoSpec, setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const REPO: RepoSpec = {
	steps: [
		{ step: "commit", message: "First" },
		{ step: "file", path: "a.txt", content: "clean\n" },
		{ step: "commit", message: "Add a" },
	],
};

describe("repository changes during a sustained event stream", () => {
	afterEach(teardown);

	it("shows a completed commit without advancing the watcher deadline", async () => {
		const app = await setup({
			repo: {
				steps: [
					...REPO.steps,
					{ step: "file", path: "a.txt", content: "changed\n" },
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.stageEverything();
		await app.settled();
		const refreshes = app.count("refresh_commit_graph");
		const cachedReads = app.count("get_commit_graph");
		const started = app.scheduler.time;
		app.stopClock();

		await app.staging.commit("Instant publication");
		await waitFor("the completed commit and empty index", () =>
			app.repo.commitRows()[0] === "Instant publication" &&
			app.staging.stagedFiles().length === 0
				? true
				: null,
		);

		expect(app.scheduler.time).toBe(started);
		expect(app.count("refresh_commit_graph")).toBe(refreshes);
		expect(app.count("get_commit_graph")).toBeGreaterThan(cachedReads);
	});

	it("shows an outside change without advancing the clock", async () => {
		const app = await setup({ repo: REPO });
		await app.repo.open();
		await app.settled();
		app.advanceBy(REPO_CHANGE_DELAY_MS);
		app.stopClock();

		app.repo.writeWorkingTreeFile("a.txt", "changed\n");
		await app.events.externalChange(app.repo.path);

		await expect(
			waitFor("the working tree row", () =>
				app.repo.commitRows().some((row) => row.includes("// WIP"))
					? true
					: null,
			),
		).resolves.toBe(true);
	});

	it("refreshes once more when the delay after a refresh ends while changes continue", async () => {
		const app = await setup({ repo: REPO });
		await app.repo.open();
		await app.settled();
		app.advanceBy(REPO_CHANGE_DELAY_MS);
		const before = app.count("refresh_commit_graph");
		app.stopClock();
		await app.events.externalChange(app.repo.path);
		await app.events.externalChange(app.repo.path);
		// The delay runs from when the refresh finished, so it must finish
		// before the clock moves: a refresh that finishes later starts its
		// own delay later, and the catch-up waits on a clock that never
		// reaches it.
		await waitFor("the first refresh to finish", () =>
			app.count("refresh_commit_graph") === before + 1 &&
			app.answeredEverything &&
			app.scheduler.pendingForeground > 0
				? true
				: null,
		);
		app.mark("the first refresh finished");

		app.advanceBy(REPO_CHANGE_DELAY_MS - 1);
		await tick();
		const beforeTheDeadline = app.count("refresh_commit_graph");
		app.advanceBy(1);
		await app.untilSent("refresh_commit_graph", before + 2);

		expect(beforeTheDeadline).toBe(before + 1);
	});

	it.each(["refresh_commit_graph", "get_status", "get_dirty_counts"] as const)(
		"sends %s once while it is unanswered and once more after its answer",
		async (command) => {
			const app = await setup({ repo: REPO });
			await app.repo.open();
			await app.settled();
			const before = app.count(command);
			const release = app.holdCommand(command);

			await keepChanging(app, 9);
			const whileUnanswered = app.count(command);
			release();
			await app.settled();

			expect(whileUnanswered).toBe(before + 1);
			expect(app.count(command)).toBe(before + 2);
		},
	);

	it("keeps refreshing the graph while a status read is unanswered", async () => {
		const app = await setup({ repo: REPO });
		await app.repo.open();
		await app.settled();
		const before = app.count("refresh_commit_graph");
		app.holdCommand("get_status");

		await keepChanging(app, 9);

		expect(app.count("refresh_commit_graph")).toBeGreaterThan(before);
	});

	it("shows a file written while a status read was unanswered", async () => {
		const app = await setup({ repo: REPO });
		await app.repo.open();
		await app.settled();
		const release = app.holdCommand("get_status");
		await keepChanging(app, 1);

		app.repo.writeWorkingTreeFile("final.txt", "final state\n");
		await app.events.externalChange(app.repo.path);
		release();
		await app.settled();
		await app.staging.open();

		expect(app.staging.unstagedFiles()).toContainEqual(
			expect.stringContaining("final.txt"),
		);
	});

	it("marks the tab of a file written while a dirty count was unanswered", async () => {
		const app = await setup({ repo: REPO });
		await app.repo.open();
		await app.settled();
		const release = app.holdCommand("get_dirty_counts");
		await keepChanging(app, 1);

		app.repo.writeWorkingTreeFile("dirty.txt", "final state\n");
		await app.events.externalChange(app.repo.path);
		release();
		await app.settled();

		expect(document.querySelector(".dirty-dot")).not.toBeNull();
	});

	it("reads the status again after a staging that an older read overlapped", async () => {
		const app = await setup({ repo: REPO });
		await app.repo.open();
		await app.settled();
		app.repo.writeWorkingTreeFile("a.txt", "changed\n");
		await app.events.externalChange(app.repo.path);
		await app.settled();
		await app.staging.open();
		const before = app.count("get_status");
		const olderRead = app.holdNextCommand("get_status");
		await keepChanging(app, 1);
		await olderRead.entered();

		const staged = app.staging.stageFile("a.txt");
		await app.untilSent("stage_file", 1);
		await waitFor("the optimistic staged row", () =>
			app.staging.stagedFiles().some((file) => file.includes("a.txt"))
				? true
				: null,
		);
		olderRead.release();
		await staged;
		await app.untilSent("get_status", before + 2);

		expect(app.staging.stagedFiles()).toContainEqual(
			expect.stringContaining("a.txt"),
		);
	});
});
