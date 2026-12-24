import type { HostClient } from "../harness/host-client.js";
import type { TauriInternals } from "../harness/internals.js";

/**
 * Events the application would otherwise receive from the outside world. The
 * filesystem watcher is off in the harness, so the external-change gesture is
 * the host calling the function `src-tauri/src/watcher.rs` publishes a worktree
 * change through, which marks the cached graph unchecked and emits
 * `repo-changed`: indistinguishable downstream.
 */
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

	/** The review store poll noticing a write from outside the app, such as an
	 *  agent's reply through the CLI. The poll is off in the harness, so this is
	 *  the host making the emit the poll would. */
	async reviewStoreChanged(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("reviews-changed", null);
	}

	/** The OS focus event that arms or disarms background checks. */
	async windowFocusChanged(focused: boolean): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit(focused ? "tauri://focus" : "tauri://blur", null);
	}

	/** The rebase the user aborted in a terminal: the repository changes with no
	 *  gesture in the app, and the only thing that reaches it is the watcher. */
	async rebaseAbortedElsewhere(path: string): Promise<void> {
		await this.host.invoke("rebase_abort", { path });
		await this.externalChange(path);
	}

	/** The Cmd+F accelerator: a native menu item registered in Rust emits
	 *  `search-toggle`, so the harness's stand-in is the host making the same
	 *  emit. */
	async searchToggle(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("search-toggle", null);
	}

	/** View > File History…, or its Shift+Cmd+H accelerator: a native menu
	 *  item registered in Rust emits `file-history-find`, so the harness's
	 *  stand-in is the host making the same emit. */
	async fileHistoryChosen(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("file-history-find", null);
	}

	/** Trunk > Settings…: a native menu item registered in Rust emits
	 *  `settings-open`, so the harness's stand-in is the host making the same
	 *  emit. */
	async settingsChosen(): Promise<void> {
		await this.internals.registrationsSettled();
		await this.host.emit("settings-open", null);
	}

	/** How many filesystem watches the application holds. */
	watchers(): Promise<number> {
		return this.host.watcherCount();
	}
}
