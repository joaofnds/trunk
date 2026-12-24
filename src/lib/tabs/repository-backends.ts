import { tick } from "svelte";
import { safeInvoke, trackPending } from "../invoke.js";
import { visibilityJobsSettled } from "../refs/ref-visibility-jobs.js";
import { savedRefVisibilitySettled } from "../refs/saved-ref-visibility.js";

/** Opens and closes repositories in the backend, so that one still closing has
 *  closed before it opens again. */
export class RepositoryBackends {
	readonly #closing = new Map<string, Promise<void>>();

	async open(path: string): Promise<void> {
		await this.#closing.get(path);
		await safeInvoke("open_repo", { path });
	}

	close(
		path: string,
		command: "close_repo" | "force_close_repo",
	): Promise<void> {
		const closing = this.#closing.get(path);
		if (closing) return closing;

		const done = trackPending(closeOnceSettled(path, command)).finally(() =>
			this.#closing.delete(path),
		);
		this.#closing.set(path, done);

		return done;
	}
}

async function closeOnceSettled(
	path: string,
	command: "close_repo" | "force_close_repo",
): Promise<void> {
	// Let the old sidebar unmount, then join its graph work and any saves it started.
	await tick();
	await visibilityJobsSettled(path);
	await savedRefVisibilitySettled(path);

	await safeInvoke(command, { path }).catch((error: unknown) =>
		console.error("Closing the repository failed", error),
	);
}
