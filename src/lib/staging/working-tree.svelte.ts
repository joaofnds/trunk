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

/** Construct during component initialisation. */
export class WorkingTree {
	#status = $state.raw<WorkingTreeStatus | null>(null);
	#operation = $state.raw<Operation | null>(null);
	#bare = $state(false);
	/** A read that began before the last change does not put an older status
	 *  back. */
	#changes = 0;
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
		this.#changes += 1;
		this.#status = status;
		this.view.onstatus();
	}

	/** At once, since the operation's banner sits above the files and would
	 *  move them under a pointer already on one. */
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

	async #readStatus(): Promise<WorkingTreeStatus | null> {
		try {
			return await safeInvoke("get_status", {
				path: this.repo,
				ignoreWhitespace: this.view.ignoresWhitespace(),
			});
		} catch (e) {
			if (e instanceof TrunkError && e.code === "git_bare_repo") return null;

			throw e;
		}
	}
}
