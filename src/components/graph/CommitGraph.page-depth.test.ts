import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { graphOf, PAGE } from "../../__tests__/helpers/graph-commits.js";
import {
	commitAt,
	historyOf,
	oidAt,
} from "../../__tests__/helpers/graph-pages.js";
import { listViewport } from "../../__tests__/helpers/graph-panning.js";
import {
	drawFramesByHand,
	followScrolls,
	layOutWindow,
} from "../../__tests__/helpers/graph-window.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";
import type { GraphCommit } from "../../lib/command-replies.js";

/** A history a few pages deep, as the repository holds it before it changes. */
const HISTORY = historyOf(840);
/** No row holds it, as when the branch it is on is hidden. */
const HIDDEN = "hidden".padStart(40, "0");

let host: RepositoryReadHost;

beforeEach(() => {
	layOutWindow();
	host = RepositoryReadHost.untilTestEnds();
	host.seedGraph(graphOf(HISTORY));
});

async function openPages() {
	const handedOn: { rows: readonly GraphCommit[]; atEnd: boolean }[] = [];
	const graph = openGraph({
		refreshSignal: 0,
		oncommitschange: (rows, hasMore) =>
			handedOn.push({ rows, atEnd: !hasMore }),
	});
	await screen.findByText("commit 0");

	return { graph, handedOn, viewport: listViewport(graph.container) };
}

function lastPageAsked() {
	return host.sent("get_commit_graph").at(-1);
}

/** The first page of `rows`, as `revision` of the repository has it. */
function firstPage(rows: readonly GraphCommit[], revision: number) {
	return graphOf(rows.slice(0, PAGE), { revision });
}

describe("a jump deep into the history", () => {
	it("stays in view when a refresh of fewer rows lands after it", async () => {
		const nextFrame = drawFramesByHand();
		const { graph, handedOn, viewport } = await openPages();
		followScrolls(viewport);
		const refresh = host.holdNextReply("refresh_commit_graph");
		await graph.rerender({ refreshSignal: 1 });
		await refresh.entered;
		await graph.component.scrollToOid(oidAt(700));
		await nextFrame();
		const top = viewport.scrollTop;
		handedOn.length = 0;
		const updated = HISTORY.map((commit) => ({
			...commit,
			summary: `updated ${commit.summary}`,
		}));
		host.seedGraph(graphOf(updated, { revision: 2 }));

		refresh.release(firstPage(updated, 2));
		await repliesShown();

		expect(handedOn.map(({ rows }) => rows.length)).toEqual([HISTORY.length]);
		expect(screen.getByText("updated commit 700")).toBeInTheDocument();
		expect(viewport.scrollTop).toBe(top);
	});

	it("stays in view when a change of hidden refs replaces the graph", async () => {
		const nextFrame = drawFramesByHand();
		const { graph, viewport } = await openPages();
		followScrolls(viewport);
		await graph.component.scrollToOid(oidAt(700));
		const visible = HISTORY.filter((_, row) => row !== 1);
		host.seedGraph(graphOf(visible, { revision: 2 }));

		graph.component.showGraph(firstPage(visible, 2));
		await repliesShown();
		await nextFrame();

		expect(screen.getByText("commit 700")).toBeInTheDocument();
		expect(graph.component.loadedRows()).toBe(visible.length);
	});

	it("gives way to a later scroll while the graph catches up with the cache", async () => {
		const nextFrame = drawFramesByHand();
		const { graph, viewport } = await openPages();
		followScrolls(viewport);
		const cached = host.holdNextReply("get_commit_graph");
		await graph.rerender({ cachedGraphRevision: 2 });
		await cached.entered;
		await graph.component.scrollToOid(oidAt(700));
		const grown = [
			commitAt(0, { tag: "new", in_head_chain: true }),
			...HISTORY,
		];
		host.seedGraph(graphOf(grown, { revision: 2 }));
		const depth = host.holdNextReply("get_commit_graph");
		cached.release(firstPage(grown, 2));
		await depth.entered;
		const top = 550 * ROW_HEIGHT + 3;
		viewport.scrollTo({ top });
		await nextFrame();

		depth.release(graphOf(grown.slice(0, HISTORY.length), { revision: 2 }));
		await repliesShown();
		await nextFrame();

		expect(screen.getByText("commit 550")).toBeInTheDocument();
		expect(viewport.scrollTop).toBe(top + ROW_HEIGHT);
	});
});

describe("a graph replaced by a newer one", () => {
	it("is not put back by an older one that arrives late", async () => {
		const { graph } = await openPages();
		const newest = commitAt(0, { summary: "newest tip" });
		const older = commitAt(0, { summary: "older tip" });
		const cached = host.holdNextReply("get_commit_graph");
		await graph.rerender({ cachedGraphRevision: 3 });
		await cached.entered;
		graph.component.showGraph(graphOf([older], { revision: 2 }));
		cached.release(graphOf([newest], { revision: 3 }));
		await repliesShown();

		graph.component.showGraph(graphOf([older], { revision: 2 }));
		await repliesShown();

		expect(screen.getByText("newest tip")).toBeInTheDocument();
		expect(screen.queryByText("older tip")).toBeNull();
	});

	it("finishes reading its rows while another refresh runs", async () => {
		const { graph } = await openPages();
		await graph.component.scrollToOid(oidAt(700));
		const visible = graphOf(HISTORY.slice(1), { revision: 2 });
		const depth = host.holdNextReply("get_commit_graph");
		graph.component.showGraph(firstPage(visible.commits, 2));
		await depth.entered;
		host.holdNextReply("refresh_commit_graph");
		await graph.rerender({ refreshSignal: 1 });

		depth.release(visible);
		await repliesShown();

		expect(graph.component.loadedRows()).toBe(visible.commits.length);
	});

	it("ends where the shorter history ends", async () => {
		const { graph, handedOn } = await openPages();
		await graph.component.scrollToOid(oidAt(240));
		const shorter = graphOf(HISTORY.slice(0, PAGE), { revision: 2 });
		host.seedGraph(shorter);
		const reads = host.count("get_commit_graph");

		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();

		expect(handedOn.at(-1)?.atEnd).toBe(true);
		expect(graph.component.loadedRows()).toBe(PAGE);
		expect(host.count("get_commit_graph")).toBe(reads);
	});

	it("keeps the rows it drew when the refresh finds nothing changed", async () => {
		const { graph, handedOn } = await openPages();
		const drawn = handedOn.at(-1)?.rows;

		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();

		expect(host.count("refresh_commit_graph")).toBe(1);
		expect(handedOn.at(-1)?.rows).toBe(drawn);
	});
});

describe("a HEAD the first two pages do not hold", () => {
	it("is where the graph opens", async () => {
		const nextFrame = drawFramesByHand();
		const headRow = 405;
		const rows = Array.from({ length: 420 }, (_, row) =>
			commitAt(row, { in_head_chain: row >= headRow }),
		);
		host.seedGraph(graphOf(rows));
		const secondPage = host.holdNextReply(
			"get_commit_graph",
			({ offset }) => offset === PAGE,
		);
		const { container } = openGraph();
		await secondPage.entered;
		followScrolls(listViewport(container));

		secondPage.release(graphOf(rows.slice(PAGE, 2 * PAGE)));
		await repliesShown();
		await nextFrame();

		expect(screen.getByText(`commit ${headRow}`)).toBeInTheDocument();
	});
});

describe("a jump to a commit the graph hides", () => {
	it("reads nothing into the graph, however often it is asked for", async () => {
		const { graph } = await openPages();

		await graph.component.scrollToOid(HIDDEN);
		await graph.component.scrollToOid(HIDDEN);

		expect(graph.component.loadedRows()).toBe(PAGE);
		expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
		expect(host.count("get_commit_graph")).toBe(3);
	});

	it("leaves a jump to a visible commit to read its own page", async () => {
		const { graph } = await openPages();
		const page = host.holdNextReply("get_commit_graph");
		const hidden = graph.component.scrollToOid(HIDDEN);
		await page.entered;

		const visible = graph.component.scrollToOid(oidAt(240));
		page.release(null);
		await Promise.all([hidden, visible]);

		expect(graph.component.loadedRows()).toBe(240 + PAGE);
		expect(lastPageAsked()).toMatchObject({
			offset: PAGE,
			revision: 1,
			through: oidAt(240),
		});
	});

	it("leaves a scroll toward the end to read the next page", async () => {
		const nextFrame = drawFramesByHand();
		const { graph, viewport } = await openPages();
		const page = host.holdNextReply("get_commit_graph");
		const jump = graph.component.scrollToOid(HIDDEN);
		await page.entered;
		await fireEvent.scroll(viewport, {
			target: { scrollTop: 160 * ROW_HEIGHT },
		});
		await nextFrame();

		page.release(null);
		await jump;
		await repliesShown();

		expect(graph.component.loadedRows()).toBe(2 * PAGE);
		expect(lastPageAsked()).toEqual({
			path: "/test/repo",
			offset: PAGE,
			revision: 1,
		});
	});

	it("finds it once a replacement graph shows it", async () => {
		const { graph } = await openPages();
		const page = host.holdNextReply("get_commit_graph");
		const jump = graph.component.scrollToOid(HIDDEN);
		await page.entered;
		const shown = HISTORY.toSpliced(240, 0, { ...commitAt(0), oid: HIDDEN });
		host.seedGraph(graphOf(shown, { revision: 2 }));
		graph.component.showGraph(firstPage(shown, 2));

		page.release(null);
		await jump;

		expect(graph.component.loadedRows()).toBe(240 + PAGE);
		expect(lastPageAsked()).toMatchObject({
			offset: PAGE,
			revision: 2,
			through: HIDDEN,
		});
	});
});
