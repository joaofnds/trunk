import {
	makeBranch,
	makeCommit,
	makeRef,
	makeRemoteBranch,
} from "./factories.js";
import { aRemoteName } from "./git-names.js";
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
		has_more: false,
		checked: true,
		revision: 1,
	});
	host.seedResponse("list_refs", {
		local: [makeBranch("main", { is_head: true }), makeBranch("feature")],
		remote: [makeRemoteBranch("origin", "fix")],
		tags: [V1],
		stashes: [],
	});
	host.seedResponse("list_remotes", [aRemoteName("origin")]);
}
