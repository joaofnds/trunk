import { makeCommit, makeRef } from "./factories.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const V1 = makeRef({ short_name: "v1", name: "refs/tags/v1", ref_type: "Tag" });

/** Has `host` hold a commit for each kind of ref: `main`, checked out, the
 *  branch `feature`, `fix` on the remote `origin`, and the tag `v1`. */
export function seedBranchesAndTags(host: RepositoryReadHost): void {
	host.seedGraph({
		commits: [
			makeCommit({
				oid: "main-oid",
				summary: "on main",
				is_head: true,
				refs: [makeRef({ short_name: "main", is_head: true })],
			}),
			makeCommit({
				oid: "feature-oid",
				summary: "on feature",
				refs: [makeRef({ short_name: "feature" })],
			}),
			makeCommit({
				oid: "fix-oid",
				summary: "on origin/fix",
				refs: [
					makeRef({
						short_name: "origin/fix",
						name: "refs/remotes/origin/fix",
						ref_type: "RemoteBranch",
					}),
				],
			}),
			makeCommit({ oid: "tag-oid", summary: "tagged v1", refs: [V1] }),
		],
		max_columns: 1,
		checked: true,
		revision: 1,
	});
	host.seedResponse("list_refs", {
		local: [branch("main", true), branch("feature", false)],
		remote: [{ ...branch("origin/fix", false), remote: "origin" }],
		tags: [V1],
		stashes: [],
	});
	host.seedResponse("list_remotes", ["origin"]);
}

function branch(name: string, is_head: boolean) {
	return {
		name,
		is_head,
		upstream: null,
		ahead: 0,
		behind: 0,
		last_commit_timestamp: 0,
		remote: null,
	};
}
