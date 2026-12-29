import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	addedLineTotal,
	linesShownIn,
} from "../../__tests__/helpers/file-counts.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	closeDetails,
	pressKey,
	RepoViewSelection,
} from "../../__tests__/helpers/repo/repo-view-selection.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import RepoView from "./RepoView.svelte";

const firstStatistics = [{ path: "first.txt", insertions: 17, deletions: 2 }];
const secondStatistics = [{ path: "second.txt", insertions: 23, deletions: 2 }];

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

describe(RepoView, () => {
	describe("the statistics of a selected commit", () => {
		it("leave its files and details usable while they are read", async () => {
			host.holdNextReply("commit_stat");

			await host.openOn("first");

			expect(host.selection.details).toBe("first");
			expect(addedLineTotal()).toBeUndefined();
		});

		it("leave its files opening while they are read", async () => {
			host.holdNextReply("commit_stat");
			await host.openOn("first");

			await fireEvent.click(screen.getByText("first.txt"));

			expect(await screen.findByText("first file content")).toBeVisible();
		});

		it("join its details once they arrive", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openOn("first");

			statistics.release(firstStatistics);
			await repliesShown();

			expect(addedLineTotal()).toBe("+17");
		});

		it("count the lines of each of its files", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openOn("first");

			statistics.release(firstStatistics);
			await repliesShown();

			const file = screen.getByRole("option", { name: /first\.txt/ });
			expect(linesShownIn(file)).toEqual({ added: "+17", removed: "−2" });
		});

		it("never replace those of a commit selected since", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openOn("first");
			await host.show("second");

			statistics.release(firstStatistics);
			await repliesShown();

			expect(host.selection.details).toBe("second");
			expect(addedLineTotal()).toBe("+23");
		});

		it("open no details that were closed since", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openOn("first");
			await closeDetails();

			statistics.release(firstStatistics);
			await repliesShown();

			expect(host.selection.details).toBeNull();
		});

		it("join its details when it is selected again before they arrive", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openOn("first");
			await closeDetails();
			host.holdNextReply("commit_stat");
			await host.show("first");

			statistics.release(firstStatistics);
			await repliesShown();

			expect(addedLineTotal()).toBe("+17");
		});

		it("stay when an earlier read of them fails", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openOn("first");
			await closeDetails();
			await host.show("first");

			statistics.reject({ code: "git_error", message: "unavailable" });
			await repliesShown();

			expect(addedLineTotal()).toBe("+17");
		});

		it("are missing without a word when they cannot be read", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openOn("first");

			statistics.reject({ code: "git_error", message: "unavailable" });
			await repliesShown();

			expect(host.selection.details).toBe("first");
			expect(errorsShown()).toEqual([]);
		});

		it("bring back no commit whose files could not be read", async () => {
			const files = host.holdNextReply("list_commit_files");
			const statistics = host.holdNextReply("commit_stat");
			await host.openRepository();
			await host.selectCommit("first");
			await files.entered;
			files.reject({ code: "git_error", message: "unavailable" });
			await repliesShown();

			statistics.release(firstStatistics);
			await repliesShown();

			expect(host.selection.details).toBeNull();
		});

		describe("after a step to the next commit is taken back", () => {
			it("stay when those of the next commit arrive", async () => {
				await host.openOn("first");
				const statistics = host.holdNextReply("commit_stat");
				const second = await host.stepPending("second");
				await pressKey("k");

				await second.arrives();
				statistics.release(secondStatistics);
				await repliesShown();

				expect(host.selection).toEqual({ row: "first", details: "first" });
				expect(addedLineTotal()).toBe("+17");
			});

			it("still arrive", async () => {
				const statistics = host.holdNextReply("commit_stat");
				await host.openOn("first");
				await host.stepPending("second");
				await pressKey("k");

				statistics.release(firstStatistics);
				await repliesShown();

				expect(addedLineTotal()).toBe("+17");
			});
		});
	});
});
