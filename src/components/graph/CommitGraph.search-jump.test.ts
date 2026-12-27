import { beforeEach, describe, expect, it } from "vitest";
import { jumpTo } from "../../__tests__/helpers/graph/graph-jump.js";
import {
	commitAt,
	historyOf,
	oidAt,
	pageFrom,
} from "../../__tests__/helpers/graph/graph-pages.js";
import { graphOf, PAGE } from "../../__tests__/helpers/graph-commits.js";
import {
	centreOf,
	layOutWindow,
} from "../../__tests__/helpers/graph-window.js";
import type { HeldReply } from "../../__tests__/helpers/next-replies.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { recordScrollTops } from "../../__tests__/helpers/scroll-recorder.js";
import {
	changeNamed,
	matches,
	SearchedGraph,
} from "../../__tests__/helpers/searched-graph.js";
import CommitGraph from "./CommitGraph.svelte";

let host: RepositoryReadHost;
let search: SearchedGraph;

beforeEach(async () => {
	layOutWindow();
	host = RepositoryReadHost.untilTestEnds();
	search = await SearchedGraph.open(host, [
		changeNamed("earlier"),
		changeNamed("latest"),
		...historyOf(PAGE),
	]);
});

describe(CommitGraph, () => {
	describe("a match on a page that is not read yet", () => {
		it("is scrolled to once its page is", async () => {
			host.seedResponse("search_commits", matches("unread"));
			const page = host.holdNextReply("get_commit_graph");
			const tops = recordScrollTops();
			await search.searchFor("change");

			page.release(graphOf([changeNamed("unread")]));
			await repliesShown();

			expect(tops()).toEqual([centreOf(PAGE)]);
		});

		it("is scrolled to with the search closed when the user jumped to it another way", async () => {
			const page = host.holdNextReply("get_commit_graph");
			const tops = recordScrollTops();
			void jumpTo(search.component, "unread");
			await search.close();
			await page.entered;

			page.release(graphOf([changeNamed("unread")]));
			await repliesShown();

			expect(tops()).toEqual([centreOf(PAGE)]);
		});

		it("is reached through Next as soon as the tab returns", async () => {
			host.seedResponse("search_commits", matches("earlier", "unread"));
			await search.searchFor("change");
			await search.rerender({ tabActive: false });
			await search.rerender({ tabActive: true });
			const page = host.holdNextReply("get_commit_graph");
			const tops = recordScrollTops();

			await search.next();
			await page.entered;
			await search.wait();
			page.release(graphOf([changeNamed("unread")]));
			await repliesShown();

			expect(tops()).toEqual([centreOf(PAGE)]);
			expect(host.count("search_commits")).toBe(1);
		});
	});

	describe("a match on a page still being read when the user moves on", () => {
		let page: HeldReply<"get_commit_graph">;

		beforeEach(async () => {
			host.seedResponse("search_commits", matches("unread", "latest"));
			page = host.holdNextReply("get_commit_graph");
			await search.searchFor("earlier");
			await page.entered;
		});

		it.each([
			{
				move: "a new query",
				go: async () => {
					host.seedResponse("search_commits", matches("latest"));
					await search.searchFor("latest");
				},
				selected: "latest",
				scrolledTo: [0],
			},
			{
				move: "Next",
				go: () => search.next(),
				selected: "latest",
				scrolledTo: [0],
			},
			{
				move: "closing the search",
				go: () => search.close(),
				selected: "unread",
				scrolledTo: [],
			},
			{
				move: "a click on a commit",
				go: () => search.clickCommit("latest"),
				selected: "latest",
				scrolledTo: [],
			},
			{
				move: "an arrow key",
				go: () => search.pressOnList("ArrowDown"),
				selected: "earlier",
				scrolledTo: [],
			},
			{
				move: "a commit chosen outside the graph",
				go: async () => search.selection.show("latest"),
				selected: "unread",
				scrolledTo: [],
			},
		])(
			"is not scrolled to after $move",
			async ({ go, selected, scrolledTo }) => {
				const tops = recordScrollTops();
				await go();
				await repliesShown();

				page.release(graphOf([changeNamed("unread")]));
				await repliesShown();

				expect(tops()).toEqual(scrolledTo);
				expect(search.selections.at(-1)).toBe(selected);
				expect(search.pages.commits.length).toBe(PAGE + 1);
			},
		);
	});

	describe("a second jump while the first one's page is read", () => {
		it("reads on to its own page and scrolls there alone", async () => {
			host.seedResponse("search_commits", matches("first", "next"));
			const firstPage = host.holdNextReply("get_commit_graph");
			const nextPage = host.holdNextReply("get_commit_graph");
			const tops = recordScrollTops();
			await search.searchFor("change");
			await firstPage.entered;

			await search.next();
			firstPage.release(
				graphOf([changeNamed("first"), ...pageFrom(PAGE).slice(1)]),
			);
			nextPage.release(graphOf([changeNamed("next")]));
			await repliesShown();

			expect(search.selections).toEqual(["first", "next"]);
			expect(tops()).toEqual([centreOf(2 * PAGE)]);
			expect(await nextPage.entered).toMatchObject({
				offset: 2 * PAGE,
				through: "next",
			});
		});

		it("reads no more when that page holds its commit too", async () => {
			const page = host.holdNextReply("get_commit_graph");
			const tops = recordScrollTops();
			const first = jumpTo(search.component, oidAt(PAGE));
			await page.entered;

			const second = jumpTo(search.component, oidAt(PAGE + 1));
			page.release(graphOf([commitAt(PAGE), commitAt(PAGE + 1)]));
			await Promise.all([first, second]);

			expect(tops()).toEqual([centreOf(PAGE + 1)]);
			expect(host.count("get_commit_graph")).toBe(2);
		});
	});
});
