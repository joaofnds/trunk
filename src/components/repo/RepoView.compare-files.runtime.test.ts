import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewComparisons } from "../../__tests__/helpers/repo/repo-view-comparisons.js";
import {
	commitRow,
	listed,
	loadedFile,
} from "../../__tests__/helpers/repo-view-host.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewComparisons;

beforeEach(() => {
	host = RepoViewComparisons.untilTestEnds();
});

describe(RepoView, () => {
	describe("comparison files", () => {
		it("keeps the newest mode when reloads finish in reverse order", async () => {
			const view = await host.openForwardDiff();
			const full = host.holdNextReply("diff_compare_file");
			await view.rerender({ contentMode: "full" });
			expect(await full.entered).toMatchObject({
				options: { showFullFile: true },
			});
			const hunks = host.holdNextReply("diff_compare_file");
			await view.rerender({ contentMode: "hunk" });
			expect(await hunks.entered).toMatchObject({
				options: { showFullFile: false },
			});
			hunks.release(loadedFile("shared", "new hunks"));
			await screen.findByText("new hunks");

			full.release(loadedFile("shared", "old full file"));
			await repliesShown();

			expect(screen.queryByText("old full file")).toBeNull();
			expect(screen.getByText("new hunks")).toBeVisible();
		});

		it("ignores an earlier mode's failure while the newest mode is loading", async () => {
			const view = await host.openForwardDiff();
			const full = host.holdNextReply("diff_compare_file");
			await view.rerender({ contentMode: "full" });
			await full.entered;
			const hunks = host.holdNextReply("diff_compare_file");
			await view.rerender({ contentMode: "hunk" });
			await hunks.entered;

			full.reject({ code: "git_error", message: "stale compare load failed" });
			await repliesShown();

			expect(screen.queryByText("Could not load diff")).toBeNull();
			hunks.release(loadedFile("shared", "new hunks"));
			expect(await screen.findByText("new hunks")).toBeVisible();
		});

		it("offers a retry instead of showing the old mode after a reload fails", async () => {
			const view = await host.openForwardDiff();
			const full = host.holdNextReply("diff_compare_file");
			await view.rerender({ contentMode: "full" });
			await full.entered;

			full.reject({ code: "git_error", message: "compare full failed" });

			expect(await screen.findByText("Could not load diff")).toBeVisible();
			expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
			expect(screen.queryByText("forward diff")).toBeNull();
		});

		it("keeps the file closed when its diff arrives late", async () => {
			await host.openComparison();
			const diff = host.holdNextReply("diff_compare_file");
			await fireEvent.click(screen.getByText("shared.txt"));
			await diff.entered;
			await fireEvent.click(await screen.findByLabelText("Close diff"));

			diff.release(loadedFile("shared", "late diff"));
			await repliesShown();

			expect(screen.queryByText("late diff")).toBeNull();
			expect(screen.queryByLabelText("Close diff")).toBeNull();
		});

		it("keeps loading the new file when the previous file arrives", async () => {
			await host.openComparison([listed("old"), listed("new")]);
			const oldFile = host.holdNextReply("diff_compare_file");
			await fireEvent.click(screen.getByText("old.txt"));
			await oldFile.entered;
			const newFile = host.holdNextReply("diff_compare_file");
			await fireEvent.click(screen.getByText("new.txt"));
			await newFile.entered;
			await screen.findByText("Loading diff…");

			oldFile.release(loadedFile("old", "old content"));
			await repliesShown();

			expect(screen.queryByText("old content")).toBeNull();
			expect(screen.getByText("Loading diff…")).toBeVisible();
			newFile.release(loadedFile("new", "new content"));
			expect(await screen.findByText("new content")).toBeVisible();
		});

		it("closes a file picked while a new pair loads if that pair lacks it", async () => {
			await host.openComparison([listed("other"), listed("removed")]);
			const list = host.holdNextReply("list_compare_files");
			host.seedCommitDetails("first", "second");
			await fireEvent.click(commitRow("second"), { metaKey: true });
			await list.entered;
			await host.openComparisonFile("removed", "removed content");

			list.release([listed("other")]);

			await within(screen.getByTestId("compare-header")).findByText(
				"second change",
			);
			expect(screen.queryByLabelText("Close diff")).toBeNull();
			expect(screen.queryByText("removed.txt")).toBeNull();
			expect(screen.queryByText("removed content")).toBeNull();
		});
	});
});
