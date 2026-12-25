import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewHost } from "../../__tests__/helpers/repo-view-host.js";

let host: RepoViewHost;

beforeEach(() => {
	host = new RepoViewHost();
	host.install();
});

afterEach(() => host.dispose());

const OUTSIDE = { repo: "/repo", paths: [] };
const COMMAND = { ...OUTSIDE, command_completed: true };

describe("a change made before the view listens", () => {
	it("has the branches read again, as the first graph says one was made", async () => {
		await host.openRepository({ graphChecked: false });
		await repliesShown();

		expect(host.count("list_refs")).toBe(2);
	});
});

describe("a branch checked out in the sidebar", () => {
	it("has the branches read once, and no graph the command already rebuilt", async () => {
		host.seedBranch();
		host.answers("checkout_branch", () =>
			host.emitRepoChanged({ ...COMMAND, graph_revision: 2 }),
		);
		await host.openRepository();
		const read = host.count("list_refs");

		await fireEvent.dblClick(await screen.findByText("topic"));
		await repliesShown();

		expect(host.count("list_refs")).toBe(read + 1);
		expect(host.count("refresh_commit_graph")).toBe(0);
	});
});

describe("a command that finishes as something outside the app changes the repository", () => {
	it("has the graph read again as soon as the read under way ends", async () => {
		await host.openRepository();
		host.seedResponse("refresh_commit_graph", graphOf([], { revision: 3 }));
		const underWay = host.holdNextReply("refresh_commit_graph");
		await host.emitRepoChanged(OUTSIDE);
		await underWay.entered;

		await Promise.all([
			host.emitRepoChanged(COMMAND),
			host.emitRepoChanged(OUTSIDE),
		]);
		await repliesShown();
		underWay.release(graphOf([], { revision: 2 }));
		await repliesShown();

		expect(host.count("refresh_commit_graph")).toBe(2);
	});
});
