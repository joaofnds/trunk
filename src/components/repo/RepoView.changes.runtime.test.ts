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
