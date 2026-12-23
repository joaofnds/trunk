import { subscribeToAppEvent } from "../app-event.js";

/** The `repo-changed` payload the backend emits (`src-tauri/src/watcher/repo_changed.rs`). */
export interface RepoChanged {
	repo: string;
	/** Paths relative to the repository root. Empty denotes an unscoped change;
	 * refs-only publications are delivered only to subscribers that include refs. */
	paths: string[];
	refs_only?: boolean;
	graph_revision?: number;
	command_completed?: boolean;
	/** The server that answered for a repository on another machine ended and
	 *  another took its place (`src-tauri/src/machines/connections/attempt.rs`). It numbers its
	 *  graphs from its own start, so a revision held from before orders nothing. */
	server_replaced?: boolean;
}

export interface RepoChangeSubscriber {
	includeRefs?: boolean;
	invalidate(event: RepoChanged): void;
	run?(): Promise<void>;
	/** The listener's registration has finished. A read made before this can
	 *  miss a change reported between the read and the registration. A failed
	 *  registration finishes too, so no reader waits on events that never come. */
	listenerSettled?(): void;
}

/** Completed commands bypass the watcher deadline, including an already busy reader. */
export function requestRepoChange(
	subscriber: RepoChangeSubscriber,
	event: RepoChanged,
): void {
	if (event.command_completed && subscriber.run) {
		void subscriber
			.run()
			.catch((error: unknown) =>
				console.error("Repository refresh failed", error),
			);
	} else subscriber.invalidate(event);
}

/** Routes one repository's events to its subscriber until disposed. */
export function subscribeToRepoChanges(
	repoPath: string,
	subscriber: RepoChangeSubscriber,
): () => void {
	let disposed = false;

	const { registered, stop } = subscribeToAppEvent<RepoChanged>(
		"repo-changed",
		(event) => {
			if (event.repo !== repoPath) return;
			if (event.refs_only && !subscriber.includeRefs) return;

			requestRepoChange(subscriber, event);
		},
	);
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
