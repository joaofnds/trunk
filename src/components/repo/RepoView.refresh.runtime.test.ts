import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { makeCommit, makeFile } from "../../__tests__/helpers/factories.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewFiles } from "../../__tests__/helpers/repo-view-files.js";
import {
	loadedFile,
	selectChangedLine,
} from "../../__tests__/helpers/repo-view-host.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";

let host: RepoViewFiles;

beforeEach(() => {
	host = new RepoViewFiles();
	host.install();
});

afterEach(() => host.dispose());

describe("RepoView repository refresh", () => {
	it("reads the review list, active review, snapshots, threads and commits together on mount and panel refresh", async () => {
		const { scheduler } = await host.openRepository({ reviewActive: true });
		await screen.findByRole("region", { name: "Review threads" });

		await repliesShown();
		scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
		await repliesShown();

		expect(host.count("list_reviews")).toBe(2);
		expect(host.count("get_active_review")).toBe(2);
		expect(host.count("get_review_snapshots")).toBe(2);
		expect(host.count("list_threads")).toBe(2);
		expect(host.count("list_session_commits")).toBe(2);
	});

	it("serializes a newer repository load behind the active dirty count read", async () => {
		const initial = host.holdNextReply("get_dirty_counts");
		const next = host.holdNextReply("get_dirty_counts");
		const { rerender, scheduler } = await host.openRepository();
		expect(await initial.entered).toMatchObject({ path: "/repo" });

		await rerender({ repoPath: "/other" });
		await repliesShown();
		expect(host.count("get_dirty_counts")).toBe(1);
		initial.release({ staged: 0, unstaged: 0, conflicted: 0 });
		await repliesShown();
		scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

		expect(await next.entered).toMatchObject({ path: "/other" });
		next.release({ staged: 1, unstaged: 0, conflicted: 0 });
		expect(await screen.findByText(/\/\/ WIP/)).toBeVisible();
	});

	describe("when the graph changes outside the window", () => {
		const graphAt = (revision: number) => ({
			commits: [makeCommit({ oid: "first", summary: `revision ${revision}` })],
			max_columns: 1,
			checked: true,
			revision,
		});
		const READS = [
			"get_commit_graph",
			"refresh_commit_graph",
			"get_status",
			"get_dirty_counts",
			"get_wip_diff_stats",
			"list_stashes",
			"get_operation_state",
			"diff_unstaged",
		] as const;

		/** What the window reads from here on, once each read has a chance to run. */
		async function readsAfter(
			scheduler: FakeScheduler,
			change: () => Promise<void>,
		) {
			await repliesShown();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await repliesShown();
			const from = host.requests.length;

			await change();
			await repliesShown();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await repliesShown();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await repliesShown();

			const sent = host.commands.slice(from);
			return READS.filter((read) => sent.includes(read)).map((read) => [
				read,
				sent.filter((command) => command === read).length,
			]);
		}

		async function reportRefs(revision: number) {
			await host.emitRepoChanged({
				repo: "/repo",
				paths: [],
				refs_only: true,
				graph_revision: revision,
			});
		}

		it.each([
			{
				how: "rebuilding it",
				graph_revision: undefined,
				command: "refresh_commit_graph",
			},
			{
				how: "taking the one already built",
				graph_revision: 2,
				command: "get_commit_graph",
			},
		])(
			"reads the graph, the uncommitted totals and the stashes once each, $how",
			async ({ graph_revision, command }) => {
				host.seedResponse("get_dirty_counts", {
					staged: 0,
					unstaged: 1,
					conflicted: 0,
				});
				const { scheduler } = await host.openRepository();

				const reads = await readsAfter(scheduler, async () => {
					host.seedGraph(graphAt(2));
					await host.emitRepoChanged({
						repo: "/repo",
						paths: ["readme"],
						graph_revision,
					});
				});

				expect(await screen.findByText("revision 2")).toBeVisible();
				expect(Object.fromEntries(reads)).toMatchObject({
					[command]: 1,
					get_wip_diff_stats: 1,
					list_stashes: 1,
				});
			},
		);

		it("reads a changed ref's graph once, and neither the status nor the stashes", async () => {
			const { scheduler } = await host.openRepository();

			const reads = await readsAfter(scheduler, async () => {
				host.seedGraph(graphAt(3));
				await reportRefs(3);
			});

			expect(screen.getByText("revision 3")).toBeVisible();
			expect(reads).toEqual([["get_commit_graph", 1]]);
		});

		describe("with the tab in the background", () => {
			it("reads nothing", async () => {
				const { rerender, scheduler } = await host.openRepository();
				await rerender({ tabActive: false });

				const reads = await readsAfter(scheduler, async () => {
					host.seedGraph(graphAt(3));
					await reportRefs(3);
				});

				expect(reads).toEqual([]);
				expect(screen.queryByText("revision 3")).toBeNull();
			});

			it("catches up once the tab is shown", async () => {
				const { rerender, scheduler } = await host.openRepository();
				await rerender({ tabActive: false });
				await readsAfter(scheduler, async () => {
					host.seedGraph(graphAt(3));
					await reportRefs(3);
				});

				const reads = await readsAfter(scheduler, () =>
					rerender({ tabActive: true }),
				);

				expect(screen.getByText("revision 3")).toBeVisible();
				expect(reads).toContainEqual(["get_commit_graph", 1]);
			});
		});
	});

	const file = loadedFile("notes", "initial content");

	it("does not read the graph again when a diff that covered it closes", async () => {
		const { scheduler } = await host.openRepository();
		host.seedResponse("refresh_commit_graph", null);
		await host.emitRepoChanged({ repo: "/repo", paths: ["first.txt"] });
		await repliesShown();
		scheduler.flush();
		await repliesShown();
		const refreshes = host.count("refresh_commit_graph");
		await host.openFileOf("first");

		await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));
		await screen.findAllByTestId("commit-row");
		await repliesShown();

		expect(refreshes).toBe(1);
		expect(host.count("refresh_commit_graph")).toBe(1);
	});

	it("leaves the open diff alone when another file is written", async () => {
		const { scheduler } = await host.openUnstagedFile(file);
		const reads = host.count("diff_unstaged");
		const statusReads = host.count("get_status");

		await host.reportWrite("other.txt", scheduler);

		expect(host.count("get_status")).toBeGreaterThan(statusReads);
		expect(host.count("diff_unstaged")).toBe(reads);
		expect(screen.getByText("initial content")).toBeVisible();
	});

	it.each([file.path, ".git/index"])(
		"refreshes the open diff when %s is written",
		async (path) => {
			const { scheduler } = await host.openUnstagedFile(file);
			host.seedResponse("diff_unstaged", [
				loadedFile("notes", "updated content"),
			]);

			await host.reportWrite(path, scheduler);

			expect(screen.getByText("updated content")).toBeVisible();
		},
	);

	it("follows the open staged file when a terminal unstages it", async () => {
		host.seedStatus({ staged: [makeFile(file.path)] });
		host.seedResponse("diff_staged", [loadedFile("notes", "staged version")]);
		const { scheduler } = await host.openRepository();
		await fireEvent.click(await screen.findByText(file.path));
		await screen.findByText("staged version");
		host.seedStatus({ unstaged: [makeFile(file.path)] });
		host.seedResponse("diff_unstaged", [file]);

		await host.reportWrite(".git/index", scheduler);

		expect(await screen.findByText("initial content")).toBeVisible();
		expect(screen.getByRole("button", { name: "Stage File" })).toBeVisible();
		expect(screen.queryByRole("button", { name: "Unstage File" })).toBeNull();
	});

	describe("when the index changes under a line selection", () => {
		it("keeps the selection if the open diff is unchanged", async () => {
			const { scheduler } = await host.openUnstagedFile(file);
			await selectChangedLine("initial content");
			expect(
				screen.getByRole("button", { name: /^Stage Lines/ }),
			).toBeVisible();
			const reload = host.holdNextReply("diff_unstaged");

			await host.reportWrite(".git/index", scheduler);
			expect(await reload.entered).toMatchObject({ filePath: file.path });
			reload.release([loadedFile("notes", "initial content")]);
			await repliesShown();

			expect(
				screen.getByRole("button", { name: /^Stage Lines/ }),
			).toBeVisible();
		});

		it("keeps the selection if a file opened from the finder is unchanged", async () => {
			host.seedResponse("get_active_review", "r1");
			const { scheduler } = await host.openRepository({ reviewActive: true });
			await host.pickTrackedFile(file);
			await selectChangedLine("initial content");
			expect(
				screen.getByRole("button", { name: "Comment on 1 line" }),
			).toBeVisible();
			const reload = host.holdNextReply("open_current_file");

			await host.reportWrite(".git/index", scheduler);
			await reload.entered;
			reload.release([loadedFile("notes", "initial content")]);
			await repliesShown();

			expect(
				screen.getByRole("button", { name: "Comment on 1 line" }),
			).toBeVisible();
		});

		it("drops the selection when the open file's diff changes", async () => {
			const { scheduler } = await host.openUnstagedFile(file);
			await selectChangedLine("initial content");
			expect(
				screen.getByRole("button", { name: /^Stage Lines/ }),
			).toBeVisible();
			host.seedResponse("diff_unstaged", [
				loadedFile("notes", "updated content"),
			]);

			await host.reportWrite(".git/index", scheduler);

			expect(screen.getByText("updated content")).toBeVisible();
			expect(screen.queryByRole("button", { name: /^Stage Lines/ })).toBeNull();
		});
	});
});
