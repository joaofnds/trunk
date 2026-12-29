import type { ComponentProps } from "svelte";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import type { GraphResponse } from "../../../lib/command-replies.js";
import { makeCommit } from "../factories.js";
import { FakeRepositoryChanges } from "../fake-repository-changes.svelte.js";
import { graphOf } from "../graph-commits.js";
import type GraphOnPages from "../graph-on-pages.svelte";
import { openGraph } from "../open-graph.js";

export function graphAt(revision: number): GraphResponse {
	return graphOf(
		[
			makeCommit({
				oid: "head",
				summary: `revision ${revision}`,
				in_head_chain: true,
			}),
		],
		{ revision },
	);
}

interface GraphOnView
	extends Omit<ComponentProps<typeof GraphOnPages>, "changes"> {
	readonly listening: boolean;
}

export function mountGraphAt(
	clock: FakeScheduler,
	revision: number,
	{ listening = true, ...given }: Partial<GraphOnView> = {},
) {
	const changes = new FakeRepositoryChanges();
	changes.graphRevision = revision;
	changes.listening = listening;

	return openGraph(
		{ repoPath: "/repo", ...given },
		{ scheduler: clock, changes },
	);
}

export function uncheckedGraphAt(revision: number): GraphResponse {
	return { ...graphAt(revision), is_current: false };
}
