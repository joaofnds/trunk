import type { TabStates } from "../../../lib/tabs/tab-states.svelte.js";
import { RepositoryReadHost } from "../repository-read-host.js";

const CLOSED = {
	id: "first",
	repoPath: "/repos/trunk",
	repoName: "trunk",
};

export async function pushOutlivingItsTab(
	states: TabStates,
): Promise<() => Promise<void>> {
	const reply = RepositoryReadHost.untilTestEnds().holdNextReply("git_push");
	states.create(CLOSED);
	const pushing = states.of(CLOSED.id).remoteState.push(CLOSED.repoPath);
	await reply.entered;
	states.drop(CLOSED);

	return () => {
		reply.release("something");
		return pushing;
	};
}
