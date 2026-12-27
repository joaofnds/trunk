import { screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { diffSizeSegment } from "../../__tests__/helpers/graph/diff-size-segment.js";
import {
	graphAt,
	mountGraphAt,
	uncheckedGraphAt,
} from "../../__tests__/helpers/graph/graph-at-revision.js";
import { historyOf } from "../../__tests__/helpers/graph/graph-pages.js";
import { additionsOn } from "../../__tests__/helpers/graph/graph-stats.js";
import { jumpToFetchedCommit } from "../../__tests__/helpers/graph/newer-graph.js";
import { readSecondPage } from "../../__tests__/helpers/graph/second-page-reader.js";
import { PAGE } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import CommitGraph from "./CommitGraph.svelte";

let host: RepositoryReadHost;
let clock: FakeScheduler;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	clock = new FakeScheduler();
	stubVirtualListLayout({ viewportHeight: 200 });
});

describe(CommitGraph, () => {
	describe("before its first page", () => {
		it("shows no uncommitted changes row alone while the stored ref visibility is read", async () => {
			host.seedGraph(graphAt(5));
			const view = mountGraphAt(clock, 5, {
				wipCount: 2,
				hiddenRefsKnown: false,
			});
			await tick();
			const rowsBeforeThePage = screen.queryAllByTestId("commit-row-summary");

			await view.rerender({ hiddenRefsKnown: true });

			expect(rowsBeforeThePage).toEqual([]);
			await screen.findByText("revision 5");
			expect(screen.getAllByTestId("commit-row-summary")).toHaveLength(2);
		});
	});

	describe("automatic ref updates", () => {
		it("refreshes a first page that predates a reported change", async () => {
			host.seedGraph(uncheckedGraphAt(5));
			host.seedResponse("refresh_commit_graph", graphAt(6));
			mountGraphAt(clock, 5);

			await screen.findByText("revision 6");

			expect(host.count("refresh_commit_graph")).toBe(1);
		});

		it("shows a later unchecked graph as it stands", async () => {
			host.seedGraph(graphAt(5));
			host.seedResponse("refresh_commit_graph", graphAt(7));
			const view = mountGraphAt(clock, 5);
			await screen.findByText("revision 5");

			view.pages.show(uncheckedGraphAt(6));
			await tick();

			expect(screen.getByText("revision 6")).toBeInTheDocument();
			expect(host.count("refresh_commit_graph")).toBe(0);
		});

		it("refreshes a first graph shown by a visibility push that predates a reported change", async () => {
			host.seedResponse("refresh_commit_graph", graphAt(6));
			const view = mountGraphAt(clock, 5, { hiddenRefsKnown: false });

			view.pages.show(uncheckedGraphAt(5));
			view.props.hiddenRefsKnown = true;

			await screen.findByText("revision 6");
			expect(host.count("refresh_commit_graph")).toBe(1);
		});

		it("reads no further page once a visibility push has shown the first graph", async () => {
			const view = mountGraphAt(clock, 5, { hiddenRefsKnown: false });

			view.pages.show({
				...graphAt(5),
				commits: historyOf(PAGE),
				has_more: true,
			});
			view.props.hiddenRefsKnown = true;
			await repliesShown();
			expect(host.count("get_commit_graph")).toBe(0);
		});

		it("reads no page until the view's repo-changed listener is registered", async () => {
			host.seedGraph(graphAt(5));
			const view = mountGraphAt(clock, 5, { listening: false });
			await tick();
			const pagesBeforeRegistration = host.count("get_commit_graph");

			view.changes.listening = true;

			expect(pagesBeforeRegistration).toBe(0);
			await screen.findByText("revision 5");
		});

		it("uses the pending initial page when its revision already matches the publication", async () => {
			const first = host.holdNextReply("get_commit_graph");
			host.seedGraph(graphAt(5));
			mountGraphAt(clock, 5);
			await first.entered;
			await repliesShown();

			expect(host.count("get_commit_graph")).toBe(1);
			first.release(graphAt(5));
			await screen.findByText("revision 5");
			await repliesShown();

			expect(host.count("get_commit_graph")).toBe(1);
		});

		it("catches a newer publication arriving before the initial page resolves", async () => {
			const first = host.holdNextReply("get_commit_graph");
			const newer = host.holdNextReply("get_graph_prefix");
			const view = mountGraphAt(clock, 1);
			await first.entered;

			await view.changes.publish(6);
			expect(host.count("get_commit_graph")).toBe(1);
			first.release(graphAt(5));
			await newer.entered;
			newer.release(graphAt(6));
			await screen.findByText("revision 6");

			expect(host.count("get_commit_graph")).toBe(1);
			expect(host.count("refresh_commit_graph")).toBe(0);
		});

		it("ignores equal and older publications after a graph has loaded", async () => {
			host.seedGraph(graphAt(5));
			const view = mountGraphAt(clock, 5);
			await screen.findByText("revision 5");

			await view.changes.publish(5);
			await view.changes.publish(4);
			clock.advanceBy(200);
			await repliesShown();

			expect(host.count("get_graph_prefix")).toBe(0);
		});

		describe("that reach a row of the second loaded page", () => {
			const ROW = 250;

			it("keep both pages, read again in one go", async () => {
				const { view, fetchBranchOnto } = await readSecondPage(
					host,
					clock,
					ROW,
				);

				await fetchBranchOnto(ROW);

				expect(view.pages.commits).toHaveLength(2 * PAGE);
				expect(host.sent("get_graph_prefix")).toEqual([
					{ path: "/repo", loaded: 2 * PAGE },
				]);
				expect(host.count("refresh_commit_graph")).toBe(0);
			});

			it("keep the row selected", async () => {
				const { fetchBranchOnto } = await readSecondPage(host, clock, ROW);

				await fetchBranchOnto(ROW);

				expect(
					screen
						.getByText(`commit ${ROW}`)
						.closest('[data-testid="commit-row"]'),
				).toHaveAttribute("aria-selected", "true");
			});

			it("keep the row's numbers without reading them again", async () => {
				const { fetchBranchOnto } = await readSecondPage(host, clock, ROW);
				const reads = host.count("get_commit_stats");

				await fetchBranchOnto(ROW);
				await repliesShown();

				expect(additionsOn(ROW)).toBeTruthy();
				expect(host.count("get_commit_stats")).toBe(reads);
			});
		});

		it("recovers a backend graph_changed stats rejection through the cached graph", async () => {
			const oldStats = host.holdNextReply("get_commit_stats");
			host.seedGraph(graphAt(1));
			mountGraphAt(clock, 1);
			await oldStats.entered;
			host.seedGraph(graphAt(2), {
				head: { files_changed: 1, insertions: 0, deletions: 22 },
			});

			oldStats.reject({ code: "graph_changed", message: "Graph changed" });
			await screen.findByText("revision 2");
			await waitFor(() => expect(diffSizeSegment("delete")).toBeTruthy());

			expect(host.count("get_graph_prefix")).toBe(1);
			expect(host.count("refresh_commit_graph")).toBe(0);
			expect(
				host.requests
					.filter(({ cmd }) => cmd === "get_commit_stats")
					.map(({ args }) => args.revision),
			).toEqual([1, 2]);
		});

		it("drops a stats reply from the old revision while the replacement stats are pending", async () => {
			const oldStats = host.holdNextReply("get_commit_stats");
			const newStats = host.holdNextReply("get_commit_stats");
			host.seedGraph(graphAt(1));
			const view = mountGraphAt(clock, 1);
			await oldStats.entered;
			host.seedGraph(graphAt(2));

			await view.changes.publish(2);
			await screen.findByText("revision 2");
			oldStats.release({
				head: { files_changed: 1, insertions: 11, deletions: 0 },
			});
			await waitFor(() => expect(clock.pendingForeground).toBeGreaterThan(0));
			clock.flush();
			await newStats.entered;
			await tick();

			expect(diffSizeSegment("add")).toBeNull();
			newStats.release({
				head: { files_changed: 1, insertions: 0, deletions: 22 },
			});
			await waitFor(() => expect(diffSizeSegment("delete")).toBeTruthy());
		});
	});

	describe("jumping to a commit that only a newer graph holds", () => {
		it("reads the newer graph once the host refuses a page of the shown one", async () => {
			const fetched = await jumpToFetchedCommit(host, clock);

			expect(host.sent("get_commit_graph").at(-1)).toEqual({
				path: "/repo",
				offset: PAGE,
				revision: 1,
				through: fetched,
			});
			expect(host.count("get_graph_prefix")).toBe(1);
			expect(host.count("refresh_commit_graph")).toBe(0);
		});

		it("keeps the numbers of a commit that both graphs hold", async () => {
			await jumpToFetchedCommit(host, clock);
			await waitFor(() => expect(host.count("get_commit_stats")).toBe(2));
			await repliesShown();

			expect(additionsOn(0)).toBeTruthy();
		});
	});
});
