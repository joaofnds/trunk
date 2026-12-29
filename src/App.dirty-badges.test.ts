import { waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";
import { REPO_CHANGE_DELAY_MS } from "./lib/coalesced-task.js";

const FILE_CHANGED = { kind: "files", paths: ["file.txt"] } as const;

describe(App, () => {
	describe("the dirty badge of a tab that has not been shown", () => {
		let app: StartupHarness;

		beforeEach(async () => {
			app = StartupHarness.withThreeTabs();
			await app.launch();
		});

		it("shows for uncommitted changes once the repository opens", async () => {
			app.host.seedResponse("is_worktree_dirty", true);

			await app.prepareNextRepository();

			expect(app.dirty("first")).toBe(true);
		});

		it("goes when a change leaves the repository clean", async () => {
			app.host.seedResponse("is_worktree_dirty", true);
			await app.prepareNextRepository();
			app.host.seedResponse("is_worktree_dirty", false);

			await app.host.emitRepoChanged("/first", FILE_CHANGED);
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await repliesShown();

			expect(app.dirty("first")).toBe(false);
		});

		it("stays when the repository's changes cannot be read", async () => {
			app.host.seedResponse("is_worktree_dirty", true);
			await app.prepareNextRepository();
			const read = app.host.holdNextReply("is_worktree_dirty");

			await app.host.emitRepoChanged("/first", FILE_CHANGED);
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await read.entered;
			read.reject({ code: "git_error", message: "the index will not read" });
			await repliesShown();

			expect(app.dirty("first")).toBe(true);
		});

		it("looks for changes without reading the history", async () => {
			await app.prepareNextRepository();

			await app.host.emitRepoChanged("/first", FILE_CHANGED);
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await repliesShown();

			expect(app.paths("get_commit_graph")).toEqual(["/active"]);
		});

		it("follows a finished command without waiting for the delay between reads", async () => {
			await app.prepareNextRepository();
			app.host.seedResponse("is_worktree_dirty", true);

			await app.host.emitRepoChanged("/first", {
				kind: "command",
				revision: null,
			});

			await waitFor(() => expect(app.dirty("first")).toBe(true));
		});

		it("ignores a read that finishes after the tab is shown", async () => {
			const read = app.host.holdNextReply("is_worktree_dirty");
			await app.prepareNextRepository();
			await read.entered;
			await app.activate("first");
			await waitFor(() =>
				expect(app.paths("get_commit_graph")).toContain("/first"),
			);
			await repliesShown();

			read.release(true);
			await repliesShown();

			expect(app.dirty("first")).toBe(false);
		});

		describe("while a read is still running", () => {
			let readsBefore: number;
			let finishRead: () => void;

			beforeEach(async () => {
				await app.prepareNextRepository();
				await app.prepareNextRepository();

				readsBefore = app.host.count("is_worktree_dirty");
				const read = app.host.holdNextReply("is_worktree_dirty");
				finishRead = () => read.release(false);

				await app.host.emitRepoChanged("/first", FILE_CHANGED);
				app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
				await read.entered;

				app.host.seedResponse("is_worktree_dirty", true);
			});

			it("reads once more for every change made meanwhile", async () => {
				await app.host.emitRepoChanged("/first", FILE_CHANGED);
				app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
				await app.host.emitRepoChanged("/first", FILE_CHANGED);
				app.clock.advanceBy(REPO_CHANGE_DELAY_MS);

				finishRead();
				await repliesShown();
				app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
				await waitFor(() => expect(app.dirty("first")).toBe(true));

				expect(app.host.count("is_worktree_dirty")).toBe(readsBefore + 2);
			});

			it("reads again for a finished command as soon as the first read ends", async () => {
				await app.host.emitRepoChanged("/first", {
					kind: "command",
					revision: null,
				});

				finishRead();
				await waitFor(() => expect(app.dirty("first")).toBe(true));

				expect(app.host.count("is_worktree_dirty")).toBe(readsBefore + 2);
			});
		});
	});
});
