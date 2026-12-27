import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";

import { makeFile } from "../../__tests__/helpers/factories.js";

import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	firstCommitAt,
	readsAfter,
	reportRefs,
} from "../../__tests__/helpers/repo/counted-reads.js";
import { RepoViewFiles } from "../../__tests__/helpers/repo/repo-view-files.js";
import {
	loadedFile,
	selectChangedLine,
} from "../../__tests__/helpers/repo-view-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewFiles;

beforeEach(() => {
	host = RepoViewFiles.untilTestEnds();
});

describe(RepoView, () => {
	describe("repository refresh", () => {
		const file = loadedFile("notes", "initial content");

		it("reads the reviews once on mount and once more on panel refresh", async () => {
			const { scheduler } = await host.openRepository({ reviewActive: true });
			await screen.findByRole("region", { name: "Review threads" });

			await repliesShown();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await repliesShown();

			expect(host.count("read_reviews")).toBe(2);
		});

		it("draws the uncommitted changes from the status that lists their files", async () => {
			host.seedStatus({ unstaged: [makeFile(file.path)] });

			await host.openRepository();

			expect(await screen.findByText(/\/\/ WIP/)).toBeVisible();
		});

		it("lists the changed files as soon as a commit closes", async () => {
			host.seedStatus({ unstaged: [makeFile(file.path)] });
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			host.holdNextReply("get_status");

			await fireEvent.keyDown(window, { key: "Escape" });

			expect(await screen.findByTestId("staging-file")).toHaveAttribute(
				"data-path",
				file.path,
			);
		});

		describe("when the graph changes outside the window", () => {
			it.each([
				{
					how: "rebuilding it",
					change: { kind: "files", paths: ["readme"] },
					command: "refresh_commit_graph",
				},
				{
					how: "taking the one already built",
					change: { kind: "refs", revision: 2, worktree_context_changed: true },
					command: "get_graph_prefix",
				},
			] as const)(
				"reads the graph, the status, the uncommitted totals and the stashes once each, $how",
				async ({ change, command }) => {
					host.seedStatus({ unstaged: [makeFile("readme")] });
					const { scheduler } = await host.openRepository();

					const reads = await readsAfter(host, scheduler, async () => {
						host.seedGraph(firstCommitAt(2));
						await host.emitRepoChanged("/repo", change);
					});

					expect(await screen.findByText("revision 2")).toBeVisible();
					expect(Object.fromEntries(reads)).toMatchObject({
						[command]: 1,
						get_status: 1,
						get_wip_diff_stats: 1,
						list_stashes: 1,
					});
				},
			);

			it("reads a changed ref's graph once, and neither the status nor the stashes", async () => {
				const { scheduler } = await host.openRepository();

				const reads = await readsAfter(host, scheduler, async () => {
					host.seedGraph(firstCommitAt(3));
					await reportRefs(host, 3);
				});

				expect(screen.getByText("revision 3")).toBeVisible();
				expect(reads).toEqual([["get_graph_prefix", 1]]);
			});

			describe("with the tab in the background", () => {
				it("reads nothing", async () => {
					const { rerender, scheduler } = await host.openRepository();
					await rerender({ tabActive: false });

					const reads = await readsAfter(host, scheduler, async () => {
						host.seedGraph(firstCommitAt(3));
						await reportRefs(host, 3);
					});

					expect(reads).toEqual([]);
					expect(screen.queryByText("revision 3")).toBeNull();
				});

				it("catches up once the tab is shown", async () => {
					const { rerender, scheduler } = await host.openRepository();
					await rerender({ tabActive: false });
					await readsAfter(host, scheduler, async () => {
						host.seedGraph(firstCommitAt(3));
						await reportRefs(host, 3);
					});

					const reads = await readsAfter(host, scheduler, () =>
						rerender({ tabActive: true }),
					);

					expect(screen.getByText("revision 3")).toBeVisible();
					expect(reads).toContainEqual(["get_graph_prefix", 1]);
				});
			});
		});

		it("does not read the graph again when a diff that covered it closes", async () => {
			const { scheduler } = await host.openRepository();
			host.seedResponse("refresh_commit_graph", null);
			await host.emitRepoChanged("/repo", {
				kind: "files",
				paths: ["first.txt"],
			});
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
				host.seedResponse(
					"diff_unstaged",
					loadedFile("notes", "updated content"),
				);

				await host.reportWrite(path, scheduler);

				expect(screen.getByText("updated content")).toBeVisible();
			},
		);

		it("follows the open staged file when a terminal unstages it", async () => {
			host.seedStatus({ staged: [makeFile(file.path)] });
			host.seedResponse("diff_staged", loadedFile("notes", "staged version"));
			const { scheduler } = await host.openRepository();
			await fireEvent.click(await screen.findByText(file.path));
			await screen.findByText("staged version");
			host.seedStatus({ unstaged: [makeFile(file.path)] });
			host.seedResponse("diff_unstaged", file);

			await host.reportWrite(".git/index", scheduler);

			expect(await screen.findByText("initial content")).toBeVisible();
			const actions = screen.getByRole("group", { name: "File actions" });
			expect(
				within(actions).getByRole("button", { name: "Stage file" }),
			).toBeVisible();
			expect(screen.queryByRole("button", { name: "Unstage file" })).toBeNull();
		});

		describe("when the index changes under a line selection", () => {
			it("keeps the selection if the open diff is unchanged", async () => {
				const { scheduler } = await host.openUnstagedFile(file);
				await selectChangedLine("initial content");
				expect(
					screen.getByRole("button", { name: /^Stage lines/ }),
				).toBeVisible();
				const reload = host.holdNextReply("diff_unstaged");

				await host.reportWrite(".git/index", scheduler);
				expect(await reload.entered).toMatchObject({ filePath: file.path });
				reload.release(loadedFile("notes", "initial content"));
				await repliesShown();

				expect(
					screen.getByRole("button", { name: /^Stage lines/ }),
				).toBeVisible();
			});

			it("keeps the selection if a file opened from the finder is unchanged", async () => {
				new StoredReviews(host).seed("/repo", {
					review: aReview(),
					threads: [],
					commits: [],
				});
				const { scheduler } = await host.openRepository({ reviewActive: true });
				await host.pickTrackedFile(file);
				await selectChangedLine("initial content");
				expect(
					screen.getByRole("button", { name: "Comment on 1 Line" }),
				).toBeVisible();
				const reload = host.holdNextReply("open_current_file");

				await host.reportWrite(".git/index", scheduler);
				await reload.entered;
				reload.release(loadedFile("notes", "initial content"));
				await repliesShown();

				expect(
					screen.getByRole("button", { name: "Comment on 1 Line" }),
				).toBeVisible();
			});

			it("drops the selection when the open file's diff changes", async () => {
				const { scheduler } = await host.openUnstagedFile(file);
				await selectChangedLine("initial content");
				expect(
					screen.getByRole("button", { name: /^Stage lines/ }),
				).toBeVisible();
				host.seedResponse(
					"diff_unstaged",
					loadedFile("notes", "updated content"),
				);

				await host.reportWrite(".git/index", scheduler);

				expect(screen.getByText("updated content")).toBeVisible();
				expect(
					screen.queryByRole("button", { name: /^Stage lines/ }),
				).toBeNull();
			});
		});
	});
});
