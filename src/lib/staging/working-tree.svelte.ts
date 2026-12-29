import { onDestroy } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type {
	FileStatus,
	Operation,
	WorkingTreeStatus,
} from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import { failedForNoConnection } from "../machines/no-connection.js";
import type { RepositoryChanges } from "../repository-changes.js";
import type { Scheduler } from "../scheduler.js";
import { TrunkError } from "../trunk-error.js";
import { isUntracked } from "./file-discard.js";
import type { StagingAction, StagingSection } from "./working-tree-file.js";

interface WorkingTreeView {
	readonly scheduler: Scheduler;
	readonly changes: RepositoryChanges;
	readonly ignoresWhitespace: () => boolean;
	onstatus(): void;
}

const NO_FILES: readonly FileStatus[] = [];

export class WorkingTree {
	#status = $state.raw<WorkingTreeStatus | null>(null);
	#operation = $state.raw<Operation | null>(null);
	#bare = $state(false);
	/** A read that began before the last change does not put an older status
	 *  back. */
	#changeCount = 0;
	#open = true;
	readonly #reads: CoalescedTask;

	constructor(
		private readonly repo: string,
		private readonly view: WorkingTreeView,
	) {
		this.#reads = new CoalescedTask(view.scheduler, () => this.#read());
		onDestroy(() => {
			this.#open = false;
			this.#reads.dispose();
		});

		void this.refresh();
		view.changes.follow("worktree", (start) => start(this.#reads));
	}

	get known(): boolean {
		return this.#status !== null;
	}

	get bare(): boolean {
		return this.#bare;
	}

	get operation(): Operation | null {
		return this.#operation;
	}

	get merging(): boolean {
		return this.operation?.kind === "merge";
	}

	get rebasing(): boolean {
		return this.operation?.kind === "rebase";
	}

	get resolved(): boolean {
		return this.files("conflicted").length === 0;
	}

	/** Every changed file, once for each section that lists it. */
	get changed(): readonly FileStatus[] {
		const status = this.#status;
		if (status === null) return NO_FILES;

		return [...status.staged, ...status.unstaged, ...status.conflicted];
	}

	get dirty(): boolean {
		return this.changed.length > 0;
	}

	/** An untracked file is none, since no reset takes it. */
	get hasUnstagedEdits(): boolean {
		return this.files("unstaged").some((file) => !isUntracked(file));
	}

	files(section: StagingSection): readonly FileStatus[] {
		return this.#status?.[section] ?? NO_FILES;
	}

	async refresh(): Promise<void> {
		try {
			await this.#reads.run();
		} catch (error) {
			if (!failedForNoConnection(error)) {
				reportErrorToast(error, "Could not refresh the status");
			}
		}
	}

	move(path: FileKey, from: StagingSection, action: StagingAction): void {
		const status = this.#status;
		const file = status?.[from].find((listed) => fileKey(listed) === path);
		if (!status || !file) return;

		const others = (files: readonly FileStatus[]) =>
			files.filter((listed) => fileKey(listed) !== path);
		const moved = { ...status, [from]: others(status[from]) };
		if (action === "stage") {
			moved.staged = [...others(status.staged), file];
		} else if (action === "unstage") {
			moved.unstaged = [...others(status.unstaged), file];
		}

		this.#show(moved);
	}

	#show(status: WorkingTreeStatus): void {
		this.#changeCount += 1;
		this.#status = status;
		this.view.onstatus();
	}

	/** At once, since the operation's banner sits above the files and would
	 *  move them under a pointer already on one. */
	async #read(): Promise<void> {
		const countBefore = this.#changeCount;
		const [statusRead, operationRead] = await Promise.allSettled([
			this.#readStatus(),
			safeInvoke("get_operation_state", { path: this.repo }),
		]);
		if (!this.#open) return;

		if (statusRead.status === "rejected") throw statusRead.reason;

		if (countBefore === this.#changeCount) {
			this.#bare = statusRead.value === null;
			if (statusRead.value === null) return;

			this.#show(statusRead.value);
		}

		if (operationRead.status === "rejected") throw operationRead.reason;

		this.#operation = operationRead.value;
	}

	async #readStatus(): Promise<WorkingTreeStatus | null> {
		try {
			return await safeInvoke("get_status", {
				path: this.repo,
				ignoreWhitespace: this.view.ignoresWhitespace(),
			});
		} catch (error) {
			if (error instanceof TrunkError && error.code === "git_bare_repo") {
				return null;
			}

			throw error;
		}
	}
}
