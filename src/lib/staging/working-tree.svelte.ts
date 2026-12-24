import { onDestroy } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type {
	FileStatus,
	OperationInfo,
	WorkingTreeStatus,
} from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import { failedForNoConnection } from "../machines/machine-connections.svelte.js";
import { subscribeToRepoChanges } from "../repo-change-subscription.js";
import { getScheduler } from "../scheduler.js";
import type { StagingAction, StagingSection } from "./working-tree-file.js";

interface WorkingTreeView {
	/** Told each status as it is read, and each move made ahead of a read. */
	onstatus(status: WorkingTreeStatus): void;
}

const NO_FILES: FileStatus[] = [];

/** What one repository's working tree and index hold against HEAD, and the
 *  operation git is stopped in, read again on every change. Construct during
 *  component initialisation. */
export class WorkingTree {
	#status = $state.raw<WorkingTreeStatus | null>(null);
	#operation = $state.raw<OperationInfo | null>(null);
	#bare = $state(false);
	/** Counts what replaced the status, so a read that began before the last of
	 *  them does not put an older one back. */
	#changes = 0;
	#open = true;
	readonly #reads = new CoalescedTask(getScheduler(), () => this.#read());

	constructor(
		private readonly repo: string,
		private readonly view: WorkingTreeView,
	) {
		$effect(() => {
			void this.refresh();

			return subscribeToRepoChanges(repo, this.#reads);
		});
		onDestroy(() => {
			this.#open = false;
			this.#reads.dispose();
		});
	}

	/** Whether a status was read. */
	get known(): boolean {
		return this.#status !== null;
	}

	/** Whether the repository has no working tree to stage from. */
	get bare(): boolean {
		return this.#bare;
	}

	/** The operation git is stopped in, or null while there is none. */
	get operation(): OperationInfo | null {
		const operation = this.#operation;
		return operation?.op_type === "None" ? null : operation;
	}

	get merging(): boolean {
		return this.operation?.op_type === "Merge";
	}

	get rebasing(): boolean {
		return this.operation?.op_type === "Rebase";
	}

	/** Whether no file is left in conflict. */
	get resolved(): boolean {
		return this.files("conflicted").length === 0;
	}

	files(section: StagingSection): FileStatus[] {
		return this.#status?.[section] ?? NO_FILES;
	}

	/** Reads it again, and reports a read that failed. */
	async refresh(): Promise<void> {
		try {
			await this.#reads.run();
		} catch (error) {
			if (!failedForNoConnection(error))
				reportErrorToast(error, "Failed to refresh status");
		}
	}

	/** Moves a file as `action` will have, ahead of the read that says so. */
	move(path: FileKey, from: StagingSection, action: StagingAction): void {
		const status = this.#status;
		const file = status?.[from].find((listed) => fileKey(listed) === path);
		if (!status || !file) return;

		const others = (files: FileStatus[]) =>
			files.filter((listed) => fileKey(listed) !== path);
		const moved = { ...status, [from]: others(status[from]) };
		if (action === "stage") moved.staged = [...others(status.staged), file];
		else if (action === "unstage")
			moved.unstaged = [...others(status.unstaged), file];

		this.#show(moved);
	}

	#show(status: WorkingTreeStatus): void {
		this.#changes += 1;
		this.#status = status;
		this.view.onstatus(status);
	}

	/** Shows the status and the operation at once, since the operation's banner
	 *  sits above the files and would move them under a pointer already on one. */
	async #read(): Promise<void> {
		const change = this.#changes;
		const [status, operation] = await Promise.allSettled([
			this.#readStatus(),
			safeInvoke("get_operation_state", { path: this.repo }),
		]);
		if (!this.#open) return;
		if (status.status === "rejected") throw status.reason;

		if (change === this.#changes) {
			this.#bare = status.value === null;
			if (status.value === null) return;

			this.#show(status.value);
		}

		if (operation.status === "rejected") throw operation.reason;

		this.#operation = operation.value;
	}

	/** The status, or null for a bare repository, which has none. */
	async #readStatus(): Promise<WorkingTreeStatus | null> {
		try {
			return await safeInvoke("get_status", { path: this.repo });
		} catch (e) {
			if (isTrunkError(e) && e.code === "git_bare_repo") return null;
			throw e;
		}
	}
}
