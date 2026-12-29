import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewSelection } from "../../__tests__/helpers/repo/repo-view-selection.js";
import { commitRow, fileDiff } from "../../__tests__/helpers/repo-view-host.js";
import type { FileLines } from "../../lib/command-replies.js";
import type { ReviewUpdateComposer } from "../../lib/review/saved-review-composer.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

const LINES: FileLines = {
	file_path: "first.txt",
	source: "Diff",
	side: "New",
	start_line: 1,
	end_line: 1,
};
const INTERRUPTED: ReviewUpdateComposer = {
	target: {
		context: "normal",
		kind: "commit",
		commitOid: "first",
		filePath: "first.txt",
	},
	mode: "diff",
	text: "why this?",
	reviewId: null,
	captured: { cachedExcerpt: "", wholeFile: false, lines: LINES },
};

describe(RepoView, () => {
	describe("choosing another commit while an interrupted comment's one loads", () => {
		it("shows the chosen commit, with no file open over it", async () => {
			host.preferences.set("update_review_composer:/repo", INTERRUPTED);
			host.seedResponse("get_draft", {
				text: INTERRUPTED.text,
				commit_oid: "first",
				lines: LINES,
				whole_file: false,
			});
			const first = await host.pending("first", () => host.openRepository());
			await host.show("second");

			await first.arrives();

			expect(host.selection).toEqual({ row: "second", details: "second" });
			expect(host.sent("diff_commit_file")).toEqual([]);
		});
	});

	describe("choosing something else while a pressed commit loads", () => {
		it("keeps a file of the working tree on screen", async () => {
			host.seedStatus({ unstaged: [makeFile("working.txt")] });
			host.seedResponse("diff_unstaged", fileDiff("working"));
			await host.openRepository();
			const first = await host.pressPending("first");
			await fireEvent.click(screen.getByText("working.txt"));
			await screen.findByText("working file content");

			await first.arrives();

			expect(screen.getByText("working file content")).toBeVisible();
			expect(host.selection.details).toBeNull();
		});

		it("keeps a file of the commit still on show", async () => {
			await host.openOn("first");
			const second = await host.pressPending("second");
			host.seedResponse("diff_commit_file", fileDiff("first"));
			await fireEvent.click(screen.getByText("first.txt"));
			await screen.findByText("first file content");

			await second.arrives();

			expect(screen.getByText("first file content")).toBeVisible();
			expect(host.selection.details).toBe("first");
		});

		it("keeps an unchanged file picked to comment on", async () => {
			host.seedResponse("list_tracked_files", [
				{ path: "current.txt", changed: false },
			]);
			host.seedResponse("open_current_file", fileDiff("current"));
			const view = await host.openRepository();
			const first = await host.pressPending("first");
			await view.setReviewing(true);
			await fireEvent.click(await screen.findByText(/Comment on a File/));
			await fireEvent.click(
				await screen.findByRole("option", { name: "current.txt" }),
			);
			await screen.findByText("current file content");

			await first.arrives();
			await view.setReviewing(false);

			expect(screen.getByText("current file content")).toBeVisible();
			expect(host.selection.details).toBeNull();
		});

		it("compares the pressed commit with the one still on show", async () => {
			await host.openOn("first");
			const second = await host.pressPending("second");
			host.seedComparison();
			host.seedCommitDetails("first", "second");
			await fireEvent.contextMenu(commitRow("second"));
			await repliesShown();

			host.contextMenu.choose("Compare with Selected Commit");
			await repliesShown();
			await second.arrives();

			expect(host.sent("list_compare_files")).toEqual([
				{ path: "/repo", baseOid: "first", targetOid: "second" },
			]);
			expect(screen.getByTestId("compare-header")).toHaveTextContent(
				/first change.*second change/,
			);
		});

		it("keeps a comparison made since", async () => {
			await host.openOn("first");
			await host.compareCommit({ baseOid: "first", targetOid: "second" });
			const third = await host.pressPending("third");
			await host.compareCommit({ baseOid: "third", targetOid: "fourth" });

			await third.arrives();

			expect(screen.getByTestId("compare-header")).toHaveTextContent(
				/third change.*fourth change/,
			);
		});
	});
});
