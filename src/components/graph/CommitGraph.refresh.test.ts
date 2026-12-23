import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { commitAt } from "../../__tests__/helpers/graph-pages.js";
import GraphRefreshHarness from "../../__tests__/helpers/graph-refresh-harness.svelte";
import { layOutWindow } from "../../__tests__/helpers/graph-window.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { SCHEDULER } from "../../lib/scheduler.js";

let host: RepositoryReadHost;

beforeEach(() => {
	layOutWindow();
	host = RepositoryReadHost.untilTestEnds();
	host.seedGraph(graphAt(1));
});

/** A graph of one commit, whose summary says which revision it is. */
function graphAt(revision: number) {
	return graphOf(
		[commitAt(0, { summary: `revision ${revision}`, in_head_chain: true })],
		{ revision },
	);
}

/** Opens a graph in a pane that keeps count of the refreshes it asked for. No timer
 *  fires in it. */
function openPane(props: ComponentProps<typeof GraphRefreshHarness> = {}) {
	return render(GraphRefreshHarness, {
		props,
		context: new Map([[SCHEDULER, new FakeScheduler()]]),
	});
}

describe("a command that finishes while the last one's changes are still read", () => {
	async function completeCommand(): Promise<void> {
		await fireEvent.click(screen.getByText("Complete command"));
	}

	it("has the graph read once more, without waiting for a timer", async () => {
		openPane({ refreshImmediately: true, commandTarget: "graph" });
		await screen.findByText("revision 1");
		const first = host.holdNextReply("refresh_commit_graph");
		host.seedResponse("refresh_commit_graph", graphAt(3));
		await completeCommand();
		await first.entered;
		await completeCommand();
		expect(host.count("refresh_commit_graph")).toBe(1);

		first.release(graphAt(2));

		expect(await screen.findByText("revision 3")).toBeInTheDocument();
		expect(screen.queryByText("revision 2")).toBeNull();
		expect(host.count("refresh_commit_graph")).toBe(2);
	});

	it.each([
		{ read: "get_wip_diff_stats" as const, reply: { files_changed: 1 } },
		{ read: "list_stashes" as const, reply: [] },
	])(
		"has $read run once more, without waiting for a timer",
		async ({ read, reply }) => {
			host.seedResponse(read, reply);
			openPane({ refreshImmediately: true, commandTarget: "worktree" });
			await screen.findByText("revision 1");
			await waitFor(() => expect(host.count(read)).toBeGreaterThan(0));
			const before = host.count(read);
			const first = host.holdNextReply(read);
			await completeCommand();
			await first.entered;
			await completeCommand();
			expect(host.count(read)).toBe(before + 1);

			first.release(reply);
			await repliesShown();

			expect(host.count(read)).toBe(before + 2);
		},
	);
});

describe("a refresh the graph was asked for", () => {
	it("is not run again when the graph's pane reopens", async () => {
		host.seedResponse("refresh_commit_graph", graphAt(2));
		const pane = openPane();
		await screen.findByText("revision 1");
		await pane.rerender({ refreshSignal: 1 });
		await screen.findByText("revision 2");
		host.seedGraph(graphAt(2));

		await pane.rerender({ visible: false });
		await pane.rerender({ visible: true });
		await screen.findByText("revision 2");
		await repliesShown();

		expect(host.count("refresh_commit_graph")).toBe(1);
	});

	it("runs once the pane opens when it was closed at the time", async () => {
		host.seedResponse("refresh_commit_graph", graphAt(2));
		const pane = openPane({ visible: false });
		await pane.rerender({ refreshSignal: 1 });
		expect(host.count("refresh_commit_graph")).toBe(0);

		await pane.rerender({ visible: true });

		expect(await screen.findByText("revision 2")).toBeInTheDocument();
		expect(host.count("refresh_commit_graph")).toBe(1);
	});

	it("counts as done when its answer comes after the pane closed", async () => {
		const done: number[] = [];
		const refresh = host.holdNextReply("refresh_commit_graph");
		const pane = openPane({ onconsumed: (signal) => done.push(signal) });
		await screen.findByText("revision 1");
		await pane.rerender({ refreshSignal: 1 });
		await refresh.entered;
		await pane.rerender({ visible: false });
		host.seedGraph(graphAt(2));

		refresh.release(graphAt(2));
		await repliesShown();
		await pane.rerender({ visible: true });

		expect(await screen.findByText("revision 2")).toBeInTheDocument();
		expect(done).toEqual([1]);
		expect(host.count("refresh_commit_graph")).toBe(1);
	});

	it("leaves a newer one still to run when it finishes", async () => {
		const first = host.holdNextReply("refresh_commit_graph");
		host.seedResponse("refresh_commit_graph", graphAt(3));
		const pane = openPane();
		await screen.findByText("revision 1");
		await pane.rerender({ refreshSignal: 1 });
		await first.entered;
		await pane.rerender({ refreshSignal: 2 });
		first.release(graphAt(2));
		await screen.findByText("revision 2");

		await pane.rerender({ visible: false });
		await pane.rerender({ visible: true });

		expect(await screen.findByText("revision 3")).toBeInTheDocument();
		expect(host.count("refresh_commit_graph")).toBe(2);
	});

	it("waits until the graph knows which refs are hidden", async () => {
		host.seedResponse("refresh_commit_graph", graphAt(2));
		const pane = openPane({ refreshSignal: 1, visibilityResolved: false });
		await repliesShown();
		expect(host.count("refresh_commit_graph")).toBe(0);

		await pane.rerender({ visibilityResolved: true });

		expect(await screen.findByText("revision 2")).toBeInTheDocument();
		expect(host.count("refresh_commit_graph")).toBe(1);
	});
});

describe("a refresh that failed", () => {
	async function openAfterFailedRefresh() {
		host.refusesNext("refresh_commit_graph", {
			code: "graph_changed",
			message: "unstable capture",
		});
		const pane = openPane();
		await screen.findByText("revision 1");
		await pane.rerender({ refreshSignal: 1 });
		await screen.findByText("unstable capture");
		await repliesShown();

		return pane;
	}

	it("is taken back when the next one finds the graph on screen current", async () => {
		const pane = await openAfterFailedRefresh();

		await pane.rerender({ refreshSignal: 2 });

		await waitFor(() =>
			expect(screen.queryByRole("button", { name: "Retry" })).toBeNull(),
		);
	});

	it("runs again when the graph's pane reopens", async () => {
		const pane = await openAfterFailedRefresh();
		host.seedResponse("refresh_commit_graph", graphAt(2));

		await pane.rerender({ visible: false });
		await pane.rerender({ visible: true });

		expect(await screen.findByText("revision 2")).toBeInTheDocument();
		expect(host.count("refresh_commit_graph")).toBe(2);
	});
});

describe("a read of the graph nobody asked for that fails", () => {
	it("says why the graph could not catch up with the cache", async () => {
		const graph = openGraph();
		await screen.findByText("revision 1");
		host.refusesNext("get_commit_graph", {
			code: "git_error",
			message: "index is locked",
		});

		await graph.rerender({ cachedGraphRevision: 2 });
		await repliesShown();

		expect(screen.getByText("index is locked")).toBeVisible();
	});

	describe.each(["machine_not_connected", "connection_ended"] as const)(
		"as %s",
		(code) => {
			const away = { code, message: "Not connected to delta." };

			it("says nothing of a catch-up with the cache", async () => {
				const graph = openGraph();
				await screen.findByText("revision 1");
				host.refusesNext("get_commit_graph", away);

				await graph.rerender({ cachedGraphRevision: 2 });
				await repliesShown();

				expect(host.count("get_commit_graph")).toBe(2);
				expect(screen.queryByText(away.message)).toBeNull();
				expect(screen.getByText("revision 1")).toBeVisible();
			});

			it("says nothing of a refresh", async () => {
				host.refusesNext("refresh_commit_graph", away);
				const pane = openPane();
				await screen.findByText("revision 1");

				await pane.rerender({ refreshSignal: 1 });
				await repliesShown();

				expect(host.count("refresh_commit_graph")).toBe(1);
				expect(screen.queryByText(away.message)).toBeNull();
				expect(screen.getByText("revision 1")).toBeVisible();
			});
		},
	);
});
