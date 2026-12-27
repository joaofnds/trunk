import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { insideInert } from "../../__tests__/helpers/inert.js";
import { measurementsOf } from "../../__tests__/helpers/measurements-of.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { CommitHistory } from "../../__tests__/helpers/repo/commit-history.js";
import {
	closeDiffButton,
	commitDetailPane,
} from "../../__tests__/helpers/repo/repo-panes.js";
import {
	clickCommit,
	commitRow,
	listed,
	loadedFile,
	RepoViewHost,
} from "../../__tests__/helpers/repo-view-host.js";
import { renamedFrom } from "../../__tests__/helpers/shown-changed-files.js";
import type { CommandError } from "../../lib/command-replies.js";
import RepoView from "./RepoView.svelte";

const UNREADABLE: CommandError = { code: "git_error", message: "read failed" };

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe(RepoView, () => {
	describe("a commit file's diff", () => {
		it("stays open when the file's row is clicked again", async () => {
			const history = await CommitHistory.open(host, { first: ["notes"] });
			await history.openFile("notes", "first");

			await fireEvent.click(screen.getByRole("option", { name: /notes\.txt/ }));
			await repliesShown();

			expect(screen.getByText("notes in first")).toBeVisible();
		});

		it("is headed by what the commit did to the file before it is read", async () => {
			await CommitHistory.open(host, { first: ["notes"] });
			host.seedResponse("list_commit_files", [
				renamedFrom("draft.txt", "notes.txt"),
			]);
			const diff = host.holdNextReply("diff_commit_file");
			await clickCommit("first");

			await fireEvent.click(await screen.findByText("notes.txt"));
			await diff.entered;

			expect(await screen.findByText("Loading diff…")).toBeVisible();
			expect(
				getByTooltip(screen.getByTestId("diff-identity"), "Renamed"),
			).toHaveTextContent("R");
		});

		it("is timed by its path, its length and whether it shows the whole file", async () => {
			const history = await CommitHistory.open(host, { first: ["notes"] });

			const measurements = await measurementsOf(() =>
				history.openFile("notes", "first"),
			);

			expect(measurements.get("diff.openCommitFile")).toEqual({
				path: "notes.txt",
				lines: 1,
				fullFile: "false",
			});
		});

		it("shows the mode chosen last when the earlier one is read after it", async () => {
			const history = await CommitHistory.open(host, { first: ["notes"] });
			await history.openFile("notes", "first");
			const full = host.holdNextReply("diff_commit_file");
			const hunks = host.holdNextReply("diff_commit_file");
			await press("Show full file");
			await full.entered;
			await press("Show hunks");
			await hunks.entered;

			hunks.release(loadedFile("notes", "newest"));
			await screen.findByText("newest");
			full.release(loadedFile("notes", "stale"));
			await repliesShown();

			expect(screen.getByText("newest")).toBeVisible();
			expect(screen.queryByText("stale")).toBeNull();
		});

		it("says nothing of an earlier mode's failure while the one chosen last is read", async () => {
			const history = await CommitHistory.open(host, { first: ["notes"] });
			await history.openFile("notes", "first");
			const full = host.holdNextReply("diff_commit_file");
			const hunks = host.holdNextReply("diff_commit_file");
			await press("Show full file");
			await full.entered;
			await press("Show hunks");
			await hunks.entered;

			full.reject(UNREADABLE);
			await repliesShown();

			expect(screen.queryByText("Could not load diff")).toBeNull();
			expect(screen.queryByText("Loading diff…")).toBeNull();
		});

		it("stays closed when it is read after closing", async () => {
			const history = await CommitHistory.open(host, { first: ["notes"] });
			await history.openFile("notes", "first");
			const full = host.holdNextReply("diff_commit_file");
			await press("Show full file");
			await full.entered;

			await press("Close diff");
			full.release(loadedFile("notes", "read after closing"));
			await repliesShown();

			expect(screen.queryByText("read after closing")).toBeNull();
		});

		describe("when the mode chosen cannot be read", () => {
			it("shows the failure in place of the mode it left", async () => {
				const history = await CommitHistory.open(host, { first: ["notes"] });
				await history.openFile("notes", "first");
				host.refusesNext("diff_commit_file", UNREADABLE);

				await press("Show full file");

				expect(await screen.findByText("Could not load diff")).toBeVisible();
				expect(screen.queryByText("notes in first")).toBeNull();
			});

			it("reads it again on Retry", async () => {
				const history = await CommitHistory.open(host, { first: ["notes"] });
				await history.openFile("notes", "first");
				host.refusesNext("diff_commit_file", UNREADABLE);
				await press("Show full file");
				await screen.findByText("Could not load diff");

				await press("Retry");

				expect(await screen.findByText("notes in first")).toBeVisible();
			});
		});

		it("covers the graph while open", async () => {
			const history = await CommitHistory.open(host, { first: ["notes"] });

			await history.openFile("notes", "first");

			expect(insideInert(commitRow("first"))).toBe(true);
		});

		it("gives back the same graph rows, unread, when it closes", async () => {
			const history = await CommitHistory.open(host, { first: ["notes"] });
			const row = commitRow("first");
			await history.openFile("notes", "first");
			const graphReads = host.count("get_commit_graph");

			await press("Close diff");
			await repliesShown();

			expect(commitRow("first")).toBe(row);
			expect(insideInert(row)).toBe(false);
			expect(host.count("get_commit_graph")).toBe(graphReads);
		});
	});

	describe("stepping to an older commit with a file's diff open", () => {
		it("opens the same file when that commit changes it", async () => {
			const history = await CommitHistory.open(host, {
				first: ["notes"],
				second: ["other", "notes"],
			});
			await history.openFile("notes", "first");

			await history.stepToOlder();

			expect(await screen.findByText("notes in second")).toBeVisible();
		});

		it("opens that commit's first file when it does not change the open one", async () => {
			const history = await CommitHistory.open(host, {
				first: ["notes"],
				second: ["other", "third"],
			});
			await history.openFile("notes", "first");

			await history.stepToOlder();

			expect(await screen.findByText("other in second")).toBeVisible();
		});

		it("keeps the shown diff and commit until the next diff is read", async () => {
			const history = await CommitHistory.open(host, {
				first: ["notes"],
				second: ["notes"],
			});
			await history.openFile("notes", "first");
			const next = host.holdNextReply("diff_commit_file");

			await history.stepToOlder();
			await next.entered;
			await repliesShown();

			expect(screen.queryByText("Loading diff…")).toBeNull();
			expect(screen.getByText("notes in first")).toBeVisible();
			expect(commitDetailPane()).toHaveTextContent("first change");
		});

		it("shows the commit and its diff together once the diff is read", async () => {
			const history = await CommitHistory.open(host, {
				first: ["notes"],
				second: ["notes"],
			});
			await history.openFile("notes", "first");
			const next = host.holdNextReply("diff_commit_file");
			await history.stepToOlder();
			await next.entered;

			next.release(history.diff("notes", "second"));

			expect(await screen.findByText("notes in second")).toBeVisible();
			expect(commitDetailPane()).toHaveTextContent("second change");
			expect(commitDetailPane()).not.toHaveTextContent("first change");
		});

		it("moves to the commit and says so when its diff cannot be read", async () => {
			const history = await CommitHistory.open(host, {
				first: ["notes"],
				second: ["notes"],
			});
			await history.openFile("notes", "first");
			host.refuses("diff_commit_file", UNREADABLE);

			await history.stepToOlder();

			expect(await screen.findByText("Could not load diff")).toBeVisible();
			expect(commitDetailPane()).toHaveTextContent("second change");
			expect(screen.queryByText("notes in first")).toBeNull();
		});

		it("stays on the shown commit when its files cannot be listed", async () => {
			const history = await CommitHistory.open(host, {
				first: ["notes"],
				second: ["notes"],
			});
			await history.openFile("notes", "first");
			host.refusesNext("list_commit_files", UNREADABLE);

			await history.stepToOlder();
			await repliesShown();

			expect(screen.getByText("notes in first")).toBeVisible();
			expect(commitDetailPane()).toHaveTextContent("first change");
		});

		it("stays on the shown commit when the diff closes before the next is read", async () => {
			const history = await CommitHistory.open(host, {
				first: ["notes"],
				second: ["notes"],
			});
			await history.openFile("notes", "first");
			const next = host.holdNextReply("diff_commit_file");
			await history.stepToOlder();
			await next.entered;

			await press("Close diff");
			next.release(history.diff("notes", "second"));
			await repliesShown();

			expect(commitDetailPane()).toHaveTextContent("first change");
			expect(screen.queryByText("notes in second")).toBeNull();
		});

		describe("to a commit that changes nothing", () => {
			it("does not call it empty while its files are listed", async () => {
				const history = await CommitHistory.open(host, {
					first: ["notes"],
					second: [],
				});
				await history.openFile("notes", "first");
				const files = host.holdNextReply("list_commit_files");

				await history.stepToOlder();
				await files.entered;
				await repliesShown();

				expect(screen.queryByText("This commit has no changes")).toBeNull();
			});

			it("says it has no changes and keeps the graph covered", async () => {
				const history = await CommitHistory.open(host, {
					first: ["notes"],
					second: [],
				});
				await history.openFile("notes", "first");

				await history.stepToOlder();

				expect(
					await screen.findByText("This commit has no changes"),
				).toBeVisible();
				expect(insideInert(commitRow("first"))).toBe(true);
			});

			it("opens the same file again in the commit after it", async () => {
				const history = await CommitHistory.open(host, {
					first: ["notes"],
					second: [],
					third: ["other", "notes"],
				});
				await history.openFile("notes", "first");
				await history.stepToOlder();
				await screen.findByText("This commit has no changes");

				await history.stepToOlder();

				expect(await screen.findByText("notes in third")).toBeVisible();
			});
		});

		describe("and on to another before the first is read", () => {
			it.each([
				{ command: "list_commit_files" as const, late: [listed("second")] },
				{
					command: "diff_commit_file" as const,
					late: loadedFile("notes", "notes in second"),
				},
			])(
				"shows only the last when the first's $command answers after it",
				async ({ command, late }) => {
					const history = await CommitHistory.open(host, {
						first: ["notes"],
						second: ["notes"],
						third: ["notes"],
					});
					await history.openFile("notes", "first");
					const second = host.holdNextReply(command);
					await history.stepToOlder();
					await second.entered;
					await history.stepToOlder();
					await screen.findByText("notes in third");

					second.release(late);
					await repliesShown();

					expect(screen.getByText("notes in third")).toBeVisible();
					expect(screen.queryByText("notes in second")).toBeNull();
					expect(commitDetailPane()).toHaveTextContent("third change");
					expect(commitDetailPane()).not.toHaveTextContent("second.txt");
				},
			);
		});
	});

	describe("moving to a commit with no diff open", () => {
		const files = { first: ["notes"], second: ["notes"] };

		it("opens no diff when none was open", async () => {
			const history = await CommitHistory.open(host, files);
			await clickCommit("first");

			await history.stepToOlder();
			await repliesShown();

			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
			expect(closeDiffButton()).toBeNull();
		});

		it("opens no diff after the last one was closed", async () => {
			const history = await CommitHistory.open(host, files);
			await history.openFile("notes", "first");
			await press("Close diff");

			await history.stepToOlder();
			await repliesShown();

			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
			expect(closeDiffButton()).toBeNull();
		});

		it("opens no diff after the commit's details were closed over one", async () => {
			const history = await CommitHistory.open(host, files);
			await history.openFile("notes", "first");
			await press("Close commit detail");

			await clickCommit("second");
			await repliesShown();

			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
			expect(closeDiffButton()).toBeNull();
		});
	});
});
