import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	clickCommit,
	detailFor,
} from "../../__tests__/helpers/repo-view-host.js";
import {
	pressKey,
	RepoViewSelection,
} from "../../__tests__/helpers/repo-view-selection.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import { matches } from "../../__tests__/helpers/searched-graph.js";
import { aSessionCommit } from "../../__tests__/helpers/session-commit-fixture.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { TYPING_PAUSE_MS } from "../../lib/graph/graph-search.svelte.js";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

/** The branch `topic`, which is on the commit `first`. */
async function pressBranch(): Promise<void> {
	await fireEvent.click(await screen.findByText("topic"));
	await repliesShown();
}

function searchField(): Promise<HTMLElement> {
	return screen.findByPlaceholderText("Search commits…");
}

async function search(query: string): Promise<void> {
	await host.emit("search-toggle", null);
	await fireEvent.input(await searchField(), { target: { value: query } });
	await host.passes(TYPING_PAUSE_MS);
	await repliesShown();
}

describe("RepoView jumping to a branch's commit", () => {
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
		await view.rerender({ reviewActive: true });
		const reviewPanel = await screen.findByText(/Comment on a file/);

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

describe("RepoView jumping to a commit from the review", () => {
	it("scrolls nowhere once another commit was pressed", async () => {
		new StoredReviews(host).seed("/repo", {
			review: aReview(),
			threads: [],
			commits: [
				aSessionCommit({
					oid: "first",
					short_oid: "first",
					summary: "first change",
				}),
			],
		});
		const view = await host.openRepository();
		await view.rerender({
			reviewActive: true,
			onleavereview: () => void view.rerender({ reviewActive: false }),
		});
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

describe("RepoView jumping to a commit's parent", () => {
	it("scrolls to it when its link is pressed again while it loads", async () => {
		await host.openRepository();
		host.seedCommit("first");
		host.seedResponse("get_commit_detail", {
			...detailFor("first"),
			parent_oids: ["second"],
		});
		await clickCommit("first");
		const link = await screen.findByTitle(/^Go to parent second/);
		const second = await host.pending("second", () => fireEvent.click(link));
		const scrolls = recordScrolls();
		await fireEvent.click(link);

		await second.arrives();

		expect(scrolls).not.toEqual([]);
		expect(host.selection.row).toBe("second");
	});
});

describe("RepoView jumping to a search result", () => {
	it("gives way to a branch still being looked up", async () => {
		host.seedBranch();
		await host.openRepository();
		const answer = host.holdNextReply("search_commits");
		const lookup = host.holdNextReply("resolve_ref");
		await search("change");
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
		await search("change");
		const field = await searchField();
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
			await search("first");
		});

		it("keeps it selected on the way to the next match", async () => {
			await press("Next match");

			expect(host.selection).toEqual({ row: "first", details: "first" });
		});

		it("keeps it selected on Enter", async () => {
			await fireEvent.keyDown(await searchField(), { key: "Enter" });
			await repliesShown();

			expect(host.selection).toEqual({ row: "first", details: "first" });
		});
	});
});
