import { describe, expect, it } from "vitest";
import type { GraphResponse } from "../../lib/command-replies.js";
import { makeCommit } from "./factories.js";
import { graphOf } from "./graph-commits.js";
import { RepositoryReadHost } from "./repository-read-host.js";

describe(RepositoryReadHost, () => {
	describe("graph paging", () => {
		it("reads the first full page when the loaded depth is zero", async () => {
			const host = new RepositoryReadHost();
			const commits = Array.from({ length: 201 }, (_, row) =>
				makeCommit({ oid: `commit-${row}` }),
			);
			const graph = graphOf(commits, { revision: 2, has_more: false });
			host.seedGraph(graph);

			const prefix = await host.invoke<GraphResponse>("get_graph_prefix", {
				loaded: 0,
			});

			expect(prefix.commits).toHaveLength(200);
			expect(prefix.commits[0]).toEqual(commits[0]);
		});

		it("rejects an obsolete revision before looking up a target", async () => {
			const host = new RepositoryReadHost();
			host.seedGraph(graphOf([], { revision: 2 }));

			const page = host.invoke("get_commit_graph", {
				offset: 0,
				through: "hidden-tip",
				revision: 1,
			});

			await expect(page).rejects.toMatchObject({ code: "graph_changed" });
		});
	});

	describe("answers", () => {
		it("refuses a command with no seeded answer, naming it", async () => {
			const host = new RepositoryReadHost();

			const answer = host.invoke("rename_branch", {});

			await expect(answer).rejects.toMatchObject({
				message: "No answer is seeded for rename_branch",
			});
		});

		it("fails the test on disposal when the application swallowed that refusal", async () => {
			const host = new RepositoryReadHost();
			await Promise.allSettled([host.invoke("rename_branch", {})]);

			expect(() => host.dispose()).toThrow(
				"No answer is seeded for rename_branch",
			);
		});

		it("answers a command seeded with null", async () => {
			const host = new RepositoryReadHost();
			host.accepts("rename_branch");

			await expect(host.invoke("rename_branch", {})).resolves.toBeNull();
			expect(() => host.dispose()).not.toThrow();
		});
	});
});
