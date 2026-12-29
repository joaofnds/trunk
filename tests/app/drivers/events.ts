import type { HostClient } from "../harness/host-client.js";
import type { TauriInternals } from "../harness/internals.js";

/** The filesystem watcher is off in the harness, so the external-change gesture
 *  is the host calling the function `src-tauri/src/watcher.rs` publishes a
 *  worktree change through, which marks the cached graph unchecked and emits
 *  `repo-changed`: indistinguishable downstream. */
export class EventsDriver {
	constructor(
		private readonly host: HostClient,
		private readonly internals: TauriInternals,
	) {}

	/** One emit, so it waits until the application is listening. The watcher this
	 *  stands in for emits over and over and can afford to lose the first.
	 *
	 *  `paths` names what the change touched, relative to the repository root.
	 *  Omitting it emits the unscoped form every subscriber refreshes for, which
	 *  is what the write commands in `src-tauri/src/commands/` emit. */
	async externalChange(
		path: string,
		paths: readonly string[] = [],
	): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.worktreeChange(path, paths);
	}

	async reviewStoreChanged(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("reviews-changed", null);
	}

	async focusWindow(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("tauri://focus", null);
	}

	async blurWindow(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("tauri://blur", null);
	}

	async rebaseAbortedElsewhere(path: string): Promise<void> {
		await this.host.invoke("rebase_abort", { path });
		await this.externalChange(path);
	}

	async searchToggle(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("search-toggle", null);
	}

	async fileHistoryChosen(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("file-history-find", null);
	}

	async settingsChosen(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("settings-open", null);
	}

	watchers(): Promise<number> {
		return this.host.watcherCount();
	}
}
