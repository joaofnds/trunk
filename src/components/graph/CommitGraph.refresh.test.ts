import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { commitAt } from "../../__tests__/helpers/graph-pages.js";
import { layOutWindow } from "../../__tests__/helpers/graph-window.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";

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

describe("a command that finishes while the last one's changes are still read", () => {
	it("has the graph read once more, without waiting for a timer", async () => {
		const { changes } = openGraph();
		await screen.findByText("revision 1");
		const first = host.holdNextReply("refresh_commit_graph");
		host.seedResponse("refresh_commit_graph", graphAt(3));
		await changes.complete("graph");
		await first.entered;
		await changes.complete("graph");
		expect(host.count("refresh_commit_graph")).toBe(1);

		first.release(graphAt(2));

		expect(await screen.findByText("revision 3")).toBeInTheDocument();
		expect(screen.queryByText("revision 2")).toBeNull();
		expect(host.count("refresh_commit_graph")).toBe(2);
	});

	it.each([
		{
			read: "get_wip_diff_stats" as const,
			reply: { files_changed: 1, insertions: 1, deletions: 0 },
		},
		{ read: "list_stashes" as const, reply: [] },
	])(
		"has $read run once more, without waiting for a timer",
		async ({ read, reply }) => {
			host.seedResponse(read, reply);
			const { changes } = openGraph();
			await screen.findByText("revision 1");
			await waitFor(() => expect(host.count(read)).toBeGreaterThan(0));
			const before = host.count(read);
			const first = host.holdNextReply(read);
			await changes.complete("worktree");
			await first.entered;
			await changes.complete("worktree");
			expect(host.count(read)).toBe(before + 1);

			first.release(reply);
			await repliesShown();

			expect(host.count(read)).toBe(before + 2);
		},
	);
});

describe("a refresh the graph was asked for", () => {
	it("waits until the graph knows which refs are hidden", async () => {
		host.seedResponse("refresh_commit_graph", graphAt(2));
		const { changes, props } = openGraph({ visibilityResolved: false });
		await changes.change("graph");
		await repliesShown();
		expect(host.count("refresh_commit_graph")).toBe(0);

		props.visibilityResolved = true;

		expect(await screen.findByText("revision 2")).toBeInTheDocument();
		expect(host.count("refresh_commit_graph")).toBe(1);
	});
});

describe("a refresh that failed", () => {
	it("is taken back when the next one finds the graph on screen current", async () => {
		host.refusesNext("refresh_commit_graph", {
			code: "graph_changed",
			message: "unstable capture",
		});
		const { changes } = openGraph();
		await screen.findByText("revision 1");
		await changes.change("graph");
		await screen.findByText("unstable capture");
		await repliesShown();

		await changes.change("graph");

		await waitFor(() =>
			expect(screen.queryByRole("button", { name: "Retry" })).toBeNull(),
		);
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

		await graph.changes.publish(2);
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

				await graph.changes.publish(2);
				await repliesShown();

				expect(host.count("get_commit_graph")).toBe(2);
				expect(screen.queryByText(away.message)).toBeNull();
				expect(screen.getByText("revision 1")).toBeVisible();
			});

			it("says nothing of a refresh", async () => {
				host.refusesNext("refresh_commit_graph", away);
				const { changes } = openGraph();
				await screen.findByText("revision 1");

				await changes.change("graph");
				await repliesShown();

				expect(host.count("refresh_commit_graph")).toBe(1);
				expect(screen.queryByText(away.message)).toBeNull();
				expect(screen.getByText("revision 1")).toBeVisible();
			});
		},
	);
});
