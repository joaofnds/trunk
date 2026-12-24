import type { TabStates } from "../../lib/tabs/tab-states.svelte.js";
import { RepositoryReadHost } from "./repository-read-host.js";

const CLOSED = {
	id: "first",
	repoPath: "/repos/trunk",
	repoName: "trunk",
	dirty: false,
};

/** Closes a tab on `trunk` while its push still runs. Returns what has the push
 *  succeed. */
export async function pushOutlivingItsTab(
	states: TabStates,
): Promise<() => Promise<void>> {
	const reply = RepositoryReadHost.untilTestEnds().holdNextReply("git_push");
	states.create(CLOSED.id, CLOSED.repoPath);
	const pushing = states.of(CLOSED.id).remoteState.push(CLOSED.repoPath);
	await reply.entered;
	states.drop(CLOSED);

	return () => {
		reply.release(null);
		return pushing;
	};
}
