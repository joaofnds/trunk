import { subscribeToAppEvent } from "./app-event.js";

/** `src-tauri/src/watcher/repo_changed.rs` */
export interface RepoChanged {
	readonly repo: string;
	/** Empty is an unscoped change. Refs-only publications reach only
	 *  subscribers that include refs. */
	readonly paths: readonly string[];
	readonly refs_only?: boolean;
	readonly graph_revision?: number;
	readonly command_completed?: boolean;
	/** The server that took the ended one's place numbers its graphs from its
	 *  own start, so a revision held from before orders nothing. */
	readonly server_replaced?: boolean;
}

interface RepoChangeSubscriber {
	readonly includeRefs?: boolean;
	invalidate(event: RepoChanged): void;
	run?(): Promise<void>;
	/** A read made before this can miss a change reported between the read and
	 *  the registration. A failed registration settles too, so no reader waits
	 *  on events that never come. */
	listenerSettled?(): void;
}

/** Reads as soon as a read under way ends, for nobody who waits. */
export function readAtOnce(read: { run(): Promise<void> }): void {
	void read.run().catch(logFailedRefresh);
}

function logFailedRefresh(error: unknown): void {
	console.error("Repository refresh failed", error);
}

/** Completed commands bypass the watcher deadline, including an already busy reader. */
export function requestRepoChange(
	subscriber: RepoChangeSubscriber,
	event: RepoChanged,
): void {
	if (event.command_completed && subscriber.run) {
		void subscriber.run().catch(logFailedRefresh);
	} else {
		subscriber.invalidate(event);
	}
}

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
