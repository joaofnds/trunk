import { subscribeToAppEvent } from "./app-event.js";
import type { WhatChanged } from "./event-payloads.js";

interface RepoChangeSubscriber {
	readonly includeRefs?: boolean;
	invalidate(change: WhatChanged): void;
	run?(): Promise<void>;
	/** A read made before this can miss a change reported between the read and
	 *  the registration. A failed registration settles too, so no reader waits
	 *  on events that never come. */
	listenerSettled?(): void;
}

export function readAtOnce(read: { run(): Promise<void> }): void {
	void read.run().catch(logFailedRefresh);
}

function logFailedRefresh(error: unknown): void {
	console.error("Repository refresh failed", error);
}

export function requestRepoChange(
	subscriber: RepoChangeSubscriber,
	change: WhatChanged,
): void {
	if (change.kind === "command" && subscriber.run) {
		void subscriber.run().catch(logFailedRefresh);
	} else {
		subscriber.invalidate(change);
	}
}

export function leavesWorktree(change: WhatChanged): boolean {
	return change.kind === "refs" && !change.worktree_context_changed;
}

export function subscribeToRepoChanges(
	repoPath: string,
	subscriber: RepoChangeSubscriber,
): () => void {
	let disposed = false;

	const { registered, stop } = subscribeToAppEvent("repo-changed", (event) => {
		if (event.repo !== repoPath) return;

		if (leavesWorktree(event.change) && !subscriber.includeRefs) return;

		requestRepoChange(subscriber, event.change);
	});
	void registered
		.catch((error: unknown) =>
			console.error("Repository change listener failed", error),
		)
		.then(() => {
			if (!disposed) subscriber.listenerSettled?.();
		});

	return () => {
		disposed = true;
		stop();
	};
}
