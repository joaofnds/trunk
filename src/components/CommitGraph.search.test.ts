import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { layOutWindow } from "../__tests__/helpers/graph-window.js";
import { repliesShown } from "../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { matches, SearchedGraph } from "../__tests__/helpers/searched-graph.js";
import { toastsShown } from "../__tests__/helpers/shown-toasts.js";
import { _resetToasts } from "../lib/toast.svelte.js";

let host: RepositoryReadHost;

beforeEach(() => {
	_resetToasts();
	layOutWindow();
	host = RepositoryReadHost.untilTestEnds();
});

describe("a search that has yet to answer", () => {
	it("shows no match count", async () => {
		const search = await SearchedGraph.open(host);
		host.holdNextReply("search_commits");

		await search.searchFor("earlier");

		expect(screen.queryByText("0 matches")).toBeNull();
	});

	it("shows its failure in a toast, and no match count", async () => {
		const search = await SearchedGraph.open(host);
		const answer = host.holdNextReply("search_commits");
		await search.searchFor("earlier");

		answer.reject({ code: "git_error", message: "search unavailable" });
		await repliesShown();

		expect(toastsShown()).toEqual([
			{ kind: "error", message: "search unavailable" },
		]);
		expect(search.nextButton).toBeDisabled();
		expect(screen.queryByText("0 matches")).toBeNull();
	});

	it.each([
		{
			gesture: "a click on a commit",
			move: (search: SearchedGraph) => search.clickCommit("earlier"),
		},
		{
			gesture: "a key in the list",
			move: (search: SearchedGraph) => search.pressOnList("Home"),
		},
	])("leaves the selection $gesture made since", async ({ move }) => {
		const search = await SearchedGraph.open(host);
		const answer = host.holdNextReply("search_commits");
		await search.searchFor("change");

		await move(search);
		answer.release(matches("latest"));
		await repliesShown();

		expect(screen.getByText("1 of 1")).toBeVisible();
		expect(search.selections).toEqual(["earlier"]);
	});
});

describe("an answer that arrives after a newer search's", () => {
	it("is dropped", async () => {
		const search = await SearchedGraph.open(host);
		const earlier = host.holdNextReply("search_commits");
		await search.searchFor("earlier");
		host.seedResponse("search_commits", matches("latest"));
		await search.searchFor("latest");

		earlier.release(matches("earlier"));
		await repliesShown();

		expect(search.selections).toEqual(["latest"]);
		expect(screen.getByText("1 of 1")).toBeVisible();
	});

	it("is dropped when it is a failure", async () => {
		const search = await SearchedGraph.open(host);
		const earlier = host.holdNextReply("search_commits");
		await search.searchFor("earlier");
		host.seedResponse("search_commits", matches("latest", "earlier"));
		await search.searchFor("latest");

		earlier.reject({ code: "git_error", message: "search unavailable" });
		await repliesShown();

		expect(search.selections).toEqual(["latest"]);
		expect(screen.getByText("1 of 2")).toBeVisible();
		expect(toastsShown()).toEqual([]);
	});
});

describe("an answer nobody waits for any more", () => {
	it.each([
		{
			change: "the user typed on",
			move: (search: SearchedGraph) => search.type("latest"),
		},
		{
			change: "the user cleared the query",
			move: (search: SearchedGraph) => search.searchFor(""),
		},
		{
			change: "the user closed the search",
			move: (search: SearchedGraph) => search.close(),
		},
		{
			change: "the user left the tab and came back",
			move: async (search: SearchedGraph) => {
				await search.rerender({ tabActive: false });
				await search.rerender({ tabActive: true });
			},
		},
		{
			change: "the tab went to another repository and back",
			move: async (search: SearchedGraph) => {
				await search.rerender({ repoPath: "/other" });
				await search.rerender({ repoPath: "/test/repo" });
			},
		},
		{
			change: "the graph closed",
			move: (search: SearchedGraph) => search.unmount(),
		},
	])("selects nothing once $change", async ({ move }) => {
		const search = await SearchedGraph.open(host);
		const answer = host.holdNextReply("search_commits");
		await search.searchFor("earlier");

		await move(search);
		answer.release(matches("earlier"));
		await repliesShown();

		expect(search.selections).toEqual([]);
		expect(screen.queryByText("1 of 1")).toBeNull();
	});
});

describe("a search in a tab the user leaves", () => {
	it("runs once the tab returns when it had not answered", async () => {
		const search = await SearchedGraph.open(host);
		host.holdNextReply("search_commits");
		await search.searchFor("earlier");
		await search.rerender({ tabActive: false });
		host.seedResponse("search_commits", matches("earlier"));

		await search.rerender({ tabActive: true });
		await search.wait();

		expect(search.selections).toEqual(["earlier"]);
		expect(screen.getByText("1 of 1")).toBeVisible();
	});

	it("keeps the matches it had, without searching again", async () => {
		const search = await SearchedGraph.open(host);
		host.seedResponse("search_commits", matches("latest", "earlier"));
		await search.searchFor("change");

		await search.rerender({ tabActive: false });
		await search.rerender({ tabActive: true });
		await search.wait();
		await search.next();

		expect(host.count("search_commits")).toBe(1);
		expect(search.selections).toEqual(["latest", "earlier"]);
		expect(screen.getByText("2 of 2")).toBeVisible();
	});

	it("does not start while the tab is hidden", async () => {
		const search = await SearchedGraph.open(host);
		await search.type("earlier");

		await search.rerender({ tabActive: false });
		await search.wait();

		expect(host.count("search_commits")).toBe(0);
	});
});
