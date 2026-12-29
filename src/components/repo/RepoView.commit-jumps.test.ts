import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { findByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	commitSearchField,
	pressBranch,
	searchCommits,
} from "../../__tests__/helpers/repo/commit-jumps.js";
import {
	pressKey,
	RepoViewSelection,
} from "../../__tests__/helpers/repo/repo-view-selection.js";
import {
	clickCommit,
	detailFor,
} from "../../__tests__/helpers/repo-view-host.js";
import { aReviewCommit } from "../../__tests__/helpers/review-commit-fixture.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import { matches } from "../../__tests__/helpers/searched-graph.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

describe(RepoView, () => {
	describe("jumping to a branch's commit", () => {
		beforeEach(() => {
			host.seedBranch();
		});

		it("keeps the commit selected when the branch is pressed again", async () => {
			await host.openRepository();
			host.seedCommit("first");
			await pressBranch();

			await pressBranch();

			expect(host.selection).toEqual({ row: "first", details: "first" });
		});

		it("says why when the branch cannot be looked up", async () => {
			await host.openRepository();
			host.refuses("resolve_ref", {
				code: "invalid_ref",
				message: "topic is gone",
			});

			await pressBranch();

			expect(errorsShown()).toEqual(["topic is gone"]);
		});

		it("brings the open diff back over the review panel", async () => {
			const view = await host.openRepository();
			await host.openFileOf("first");
			await view.setReviewing(true);
			const reviewPanel = await screen.findByText(/Comment on a File/);

			await pressBranch();

			expect(reviewPanel).not.toBeVisible();
			expect(screen.getByText("first file content")).toBeVisible();
		});

		it("gives way to a commit pressed before the branch is looked up", async () => {
			await host.openRepository();
			const lookup = host.holdNextReply("resolve_ref");
			await pressBranch();
			await host.show("second");
			host.seedCommit("first");

			lookup.release("first");
			await repliesShown();

			expect(host.selection).toEqual({ row: "second", details: "second" });
		});

		it("scrolls nowhere once another commit was pressed", async () => {
			await host.openRepository();
			const first = await host.pending("first", pressBranch);
			await host.show("second");
			const scrolls = recordScrolls();

			await first.arrives();

			expect(scrolls).toEqual([]);
			expect(host.selection.row).toBe("second");
		});
	});

	describe("jumping to a commit from the review", () => {
		it("scrolls nowhere once another commit was pressed", async () => {
			new StoredReviews(host).seed("/repo", {
				review: aReview(),
				threads: [],
				commits: [
					aReviewCommit({
						oid: "first",
						short_oid: "first",
						summary: "first change",
					}),
				],
			});
			const view = await host.openRepository();
			await view.setReviewing(true);
			const link = await screen.findByLabelText("Jump to commit first");
			const first = await host.pending("first", () => fireEvent.click(link));
			await screen.findAllByTestId("commit-row");
			await host.show("second");
			const scrolls = recordScrolls();

			await first.arrives();

			expect(scrolls).toEqual([]);
			expect(host.selection.row).toBe("second");
		});
	});

	describe("jumping to a commit's parent", () => {
		it("scrolls to it when its link is pressed again while it loads", async () => {
			await host.openRepository();
			host.seedCommit("first");
			host.seedResponse("get_commit_detail", {
				...detailFor("first"),
				parent_oids: ["second"],
			});
			await clickCommit("first");
			const link = await findByTooltip(document.body, /^Go to parent second/);
			const second = await host.pending("second", () => fireEvent.click(link));
			const scrolls = recordScrolls();
			await fireEvent.click(link);

			await second.arrives();

			expect(scrolls).not.toEqual([]);
			expect(host.selection.row).toBe("second");
		});
	});

	describe("jumping to a search result", () => {
		it("gives way to a branch still being looked up", async () => {
			host.seedBranch();
			await host.openRepository();
			const answer = host.holdNextReply("search_commits");
			const lookup = host.holdNextReply("resolve_ref");
			await searchCommits(host, "change");
			await pressBranch();
			answer.release(matches("second"));
			await repliesShown();
			const rowWhileLookedUp = host.selection.row;
			host.seedCommit("first");

			lookup.release("first");
			await repliesShown();

			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(rowWhileLookedUp).toBeNull();
			expect(host.selection.row).toBe("first");
		});

		it("leaves the details closed when it answers after Escape", async () => {
			await host.openOn("first");
			const answer = host.holdNextReply("search_commits");
			await searchCommits(host, "change");
			const field = await commitSearchField();
			field.blur();
			await pressKey("Escape");

			answer.release(matches("second"));
			await repliesShown();

			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(host.selection.details).toBeNull();
		});

		describe("when it is the only one", () => {
			beforeEach(async () => {
				await host.openRepository();
				host.seedCommit("first");
				host.seedResponse("search_commits", matches("first"));
				await searchCommits(host, "first");
			});

			it("keeps it selected on the way to the next match", async () => {
				await press("Next match");

				expect(host.selection).toEqual({ row: "first", details: "first" });
			});

			it("keeps it selected on Enter", async () => {
				await fireEvent.keyDown(await commitSearchField(), { key: "Enter" });
				await repliesShown();

				expect(host.selection).toEqual({ row: "first", details: "first" });
			});
		});
	});
});
