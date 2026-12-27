import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { layOutWindow } from "../../__tests__/helpers/graph-window.js";
import type { HeldReply } from "../../__tests__/helpers/next-replies.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	changesAt,
	matches,
	SearchedGraph,
} from "../../__tests__/helpers/searched-graph.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { CommandError } from "../../lib/command-replies.js";
import CommitGraph from "./CommitGraph.svelte";

const GRAPH_CHANGED: CommandError = {
	code: "graph_changed",
	message: "The graph revision changed",
};

let host: RepositoryReadHost;
let search: SearchedGraph;

beforeEach(async () => {
	layOutWindow();
	host = RepositoryReadHost.untilTestEnds();
	search = await SearchedGraph.open(host);
});

describe(CommitGraph, () => {
	describe("a graph rebuilt before the first search answers", () => {
		it("leaves the typing pause as it was", async () => {
			host.seedResponse("search_commits", matches("latest"));
			await search.type("change");
			await search.wait(150);

			search.pages.show(changesAt(2, "latest"));
			await repliesShown();

			expect(host.count("search_commits")).toBe(0);
			await search.wait(50);
			expect(host.count("search_commits")).toBe(1);
			expect(search.selections).toEqual(["latest"]);
		});

		it("is searched instead, and its first match selected", async () => {
			const old = host.holdNextReply("search_commits");
			await search.searchFor("change");
			host.seedResponse("search_commits", matches("latest"));

			search.pages.show(changesAt(2, "latest"));
			old.release(matches("earlier"));
			await repliesShown();

			expect(host.sent("search_commits").at(-1)).toEqual({
				path: "/test/repo",
				query: "change",
				revision: 2,
			});
			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(search.selections).toEqual(["latest"]);
		});

		it.each([
			{
				outcome: "answers",
				settle: (old: HeldReply<"search_commits">) =>
					old.release(matches("earlier")),
			},
			{
				outcome: "fails",
				settle: (old: HeldReply<"search_commits">) =>
					old.reject({ code: "git_error", message: "old graph unavailable" }),
			},
		])(
			"keeps the user's own selection when the old search $outcome",
			async ({ settle }) => {
				const old = host.holdNextReply("search_commits");
				await search.searchFor("change");
				await search.clickCommit("latest");
				host.seedResponse("search_commits", matches("latest"));

				search.pages.show(changesAt(2, "latest"));
				settle(old);
				await repliesShown();

				expect(screen.getByText("1 of 1")).toBeVisible();
				expect(search.selections).toEqual(["latest"]);
				expect(toastsShown()).toEqual([]);
			},
		);

		it("is searched once when it is shown twice", async () => {
			host.holdNextReply("search_commits");
			await search.searchFor("change");
			const rebuilt = changesAt(2, "latest");
			host.seedResponse("search_commits", matches("latest"));

			search.pages.show(rebuilt);
			search.pages.show(rebuilt);
			await repliesShown();

			expect(host.count("search_commits")).toBe(2);
		});

		it("keeps the commit the user clicks once it is on screen", async () => {
			host.holdNextReply("search_commits");
			await search.searchFor("change");
			const answer = host.holdNextReply("search_commits");
			search.pages.show(changesAt(2, "earlier", "latest"));
			await answer.entered;

			await search.clickCommit("earlier");
			answer.release(matches("latest"));
			await repliesShown();

			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(search.selections).toEqual(["earlier"]);
		});
	});

	describe("a graph rebuilt under the matches of a search", () => {
		beforeEach(async () => {
			host.seedResponse("search_commits", matches("latest", "earlier"));
			await search.searchFor("change");
		});

		it("is searched again, and the current match stays current", async () => {
			await search.next();
			host.seedResponse(
				"search_commits",
				matches("newest", "latest", "earlier"),
			);

			search.pages.show(changesAt(2, "newest", "earlier", "latest"));
			await repliesShown();

			expect(screen.getByText("3 of 3")).toBeVisible();
			expect(search.selections).toEqual(["latest", "earlier"]);
		});

		it("keeps the current match's place when a rewrite replaced it", async () => {
			await search.next();
			host.seedResponse("search_commits", matches("latest-2", "earlier-2"));

			search.pages.show(changesAt(2, "latest-2", "earlier-2"));
			await repliesShown();

			expect(screen.getByText("2 of 2")).toBeVisible();
		});

		it("moves to the last match when the current one left the end", async () => {
			await search.next();
			host.seedResponse("search_commits", matches("latest"));

			search.pages.show(changesAt(2, "latest"));
			await repliesShown();

			expect(screen.getByText("1 of 1")).toBeVisible();
		});
	});

	describe("Next pressed while the rebuilt graph is searched", () => {
		let answer: HeldReply<"search_commits">;

		beforeEach(async () => {
			host.seedResponse("search_commits", matches("latest", "earlier"));
			await search.searchFor("change");
			answer = host.holdNextReply("search_commits");
			search.pages.show(changesAt(2, "earlier", "latest"));
			await answer.entered;
		});

		it("has no count and no current match to show, and selects nothing yet", async () => {
			await search.next();

			expect(screen.queryByText(/of 2/)).toBeNull();
			expect(
				search.container.querySelector('[data-search-standing="current"]'),
			).toBeNull();
			expect(search.selections).toEqual(["latest"]);
		});

		it("selects the match it points at once the answer has it", async () => {
			await search.next();

			answer.release(matches("latest", "earlier"));
			await repliesShown();

			expect(screen.getByText("2 of 2")).toBeVisible();
			expect(search.selections).toEqual(["latest", "earlier"]);
		});

		it("selects nothing when the match it points at is gone", async () => {
			await search.next();

			answer.release(matches("latest"));
			await repliesShown();

			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(search.selections).toEqual(["latest"]);
		});

		it("does nothing once that search has failed", async () => {
			answer.reject({ code: "git_error", message: "search unavailable" });
			await repliesShown();

			await search.pressEnter();

			expect(screen.queryByText("1 of 2")).toBeNull();
			expect(search.nextButton).toBeDisabled();
			expect(search.selections).toEqual(["latest"]);
		});

		it("waits for a graph newer still when the backend has moved on again", async () => {
			const cached = host.holdNextReply("get_graph_prefix");
			await search.next();

			answer.reject(GRAPH_CHANGED);
			await cached.entered;
			cached.release(changesAt(3, "earlier", "latest"));
			await repliesShown();

			expect(search.selections).toEqual(["latest", "earlier"]);
			expect(screen.getByText("2 of 2")).toBeVisible();
		});
	});

	describe("a search the backend refuses because the graph moved on", () => {
		it("reads the newer graph and searches it, and reports nothing", async () => {
			const refused = host.holdNextReply("search_commits");
			const cached = host.holdNextReply("get_graph_prefix");
			host.seedResponse("search_commits", matches("latest"));
			await search.searchFor("change");

			refused.reject(GRAPH_CHANGED);
			await cached.entered;
			cached.release(changesAt(2, "latest"));
			await repliesShown();

			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(search.selections).toEqual(["latest"]);
			expect(toastsShown()).toEqual([]);
		});
	});

	describe("a graph rebuilt while its tab is hidden", () => {
		beforeEach(async () => {
			host.seedResponse("search_commits", matches("latest", "earlier"));
			await search.searchFor("change");
			await search.rerender({ tabActive: false });
			host.seedResponse("search_commits", matches("latest"));
		});

		it("is searched once the tab is shown", async () => {
			search.pages.show(changesAt(2, "latest"));

			await search.rerender({ tabActive: true });
			await search.wait();

			expect(screen.getByText("1 of 1")).toBeVisible();
			expect(search.selections).toEqual(["latest"]);
			expect(host.count("search_commits")).toBe(2);
		});

		it("shows none of the old matches while the graph catches up", async () => {
			await search.changes.publish(2);
			const cached = host.holdNextReply("get_graph_prefix");

			await search.rerender({ tabActive: true });
			await cached.entered;
			await search.pressEnter();

			expect(screen.queryByText(/of 2/)).toBeNull();
			expect(search.selections).toEqual(["latest"]);
		});

		it("is searched once the graph caught up", async () => {
			await search.changes.publish(2);
			const cached = host.holdNextReply("get_graph_prefix");
			await search.rerender({ tabActive: true });
			await cached.entered;

			cached.release(changesAt(2, "latest"));
			await repliesShown();
			await search.wait();

			expect(screen.getByText("1 of 1")).toBeVisible();
		});
	});
});
