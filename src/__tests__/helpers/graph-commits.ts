import type { GraphCommit, GraphResponse } from "../../lib/command-replies.js";
import { makeCommit, makeRef } from "./factories.js";

export const TWO_COMMITS = [
	makeCommit({
		oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
		summary: "first commit",
		is_head: true,
	}),
	makeCommit({
		oid: "bbb222bbb222bbb2bbb222bbb222bbb2bbb222bb",
		summary: "second commit",
		parent_oids: ["aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa"],
	}),
];

/** The checked-out commit, on `main`. */
export const MAIN_TIP = makeCommit({
	oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
	summary: "main tip",
	is_head: true,
	refs: [makeRef({ short_name: "main", is_head: true })],
});

/** A commit the local branch `feature` points at. */
export const FEATURE_TIP = makeCommit({
	oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
	summary: "feature work",
	refs: [makeRef({ short_name: "feature" })],
});

/** A commit only the remote branch `origin/topic` points at. */
export const REMOTE_TIP = makeCommit({
	oid: "ddd444ddd444ddd4ddd444ddd444ddd4ddd444dd",
	summary: "remote work",
	refs: [
		makeRef({
			short_name: "origin/topic",
			name: "refs/remotes/origin/topic",
			ref_type: "RemoteBranch",
		}),
	],
});

/** How many commits one read of the graph answers with. */
export const PAGE = 200;

/** An answer that holds `commits`. A whole page of them has more below it unless a
 *  test says otherwise. */
export function graphOf(
	commits: readonly GraphCommit[],
	{ max_columns = 1, revision = 1, has_more = commits.length >= PAGE } = {},
): GraphResponse {
	return { commits, has_more, max_columns, revision, checked: true };
}
