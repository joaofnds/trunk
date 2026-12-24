import { describe, expect, it } from "vitest";
import type { GraphResponse } from "../../lib/command-replies.js";
import { makeCommit } from "./factories.js";
import { RepositoryReadHost } from "./repository-read-host.js";

describe("RepositoryReadHost graph paging", () => {
	it("reads the first full page when the loaded depth is zero", async () => {
		const host = new RepositoryReadHost();
		const commits = Array.from({ length: 201 }, (_, row) =>
			makeCommit({ oid: `commit-${row}` }),
		);
		const graph = {
			commits,
			max_columns: 1,
			has_more: false,
			revision: 2,
			checked: true,
		};
		host.seedGraph(graph);

		const page = await host.invoke<GraphResponse>("get_commit_graph", {
			offset: 1,
			loaded: 0,
			revision: graph.revision,
		});

		expect(page.commits).toHaveLength(200);
		expect(page.commits[0]).toEqual(commits[0]);
	});

	it("rejects an obsolete revision before looking up a target", async () => {
		const host = new RepositoryReadHost();
		host.seedGraph({
			commits: [],
			max_columns: 0,
			has_more: false,
			revision: 2,
			checked: true,
		});

		const page = host.invoke("get_commit_graph", {
			offset: 0,
			through: "hidden-tip",
			revision: 1,
		});

		await expect(page).rejects.toMatchObject({ code: "graph_changed" });
	});
});

describe("RepositoryReadHost answers", () => {
	it("refuses a command with no seeded answer, naming it", async () => {
		const host = new RepositoryReadHost();

		const answer = host.invoke("rename_branch", {});

		await expect(answer).rejects.toMatchObject({
			message: "No answer is seeded for rename_branch",
		});
	});

	it("fails the test on disposal when the application swallowed that refusal", async () => {
		const host = new RepositoryReadHost();
		await host.invoke("rename_branch", {}).catch(() => {});

		expect(() => host.dispose()).toThrow(
			"No answer is seeded for rename_branch",
		);
	});

	it("answers a command seeded with null", async () => {
		const host = new RepositoryReadHost();
		host.seedResponse("rename_branch", null);

		await expect(host.invoke("rename_branch", {})).resolves.toBeNull();
		expect(() => host.dispose()).not.toThrow();
	});
});
