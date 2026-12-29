import type { FileStatus } from "../command-replies.js";
import { ask } from "../dialog.js";
import type { CouldNot } from "../error-report.js";
import {
	displayPath,
	type FileKey,
	fileKey,
	gitPathArgument,
} from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import { machineConnections } from "../machines/machine-connections.svelte.js";
import {
	DISCARD,
	reportWriteFailure,
	STAGING,
	UNSTAGING,
	type Write,
} from "../machines/unconfirmed-writes.svelte.js";
import type { ConflictedFiles } from "../merge/conflicted-files.js";
import type { MergeSide } from "../merge/taken-lines.js";
import { plural } from "../plural.js";
import { showToast } from "../toast.svelte.js";
import { confirmFileDiscard, isUntracked } from "./file-discard.js";
import type { StagingLists } from "./staging-lists.svelte.js";
import type { WorkingTree } from "./working-tree.svelte.js";
import type { IndexAction, StagingSection } from "./working-tree-file.js";

interface StagingActionsView {
	readonly tree: WorkingTree;
	readonly lists: StagingLists;
	readonly conflicts: ConflictedFiles;
	onadvance(path: FileKey, from: StagingSection): void;
}

interface RowActions {
	readonly action: IndexAction;
	readonly verb: "Resolve" | "Stage" | "Unstage";
	file(path: FileKey): Promise<void>;
	folder(files: readonly FileStatus[]): Promise<void>;
}

/** A file is busy from the press until the status is read back, so no other
 *  action on it races this one. */
export class StagingActions {
	#busy = $state.raw<ReadonlySet<string>>(new Set());
	readonly #unconfirmed = machineConnections()?.unconfirmed;
	readonly ofRows: Readonly<Record<StagingSection, RowActions>> = {
		conflicted: {
			action: "stage",
			verb: "Resolve",
			file: (path) => this.#resolveFile(path),
			folder: (files) => this.#resolve(files),
		},
		unstaged: {
			action: "stage",
			verb: "Stage",
			file: (path) => this.#stageFile(path),
			folder: (files) => this.#stage(files),
		},
		staged: {
			action: "unstage",
			verb: "Unstage",
			file: (path) => this.#unstageFile(path),
			folder: (files) => this.#unstage(files),
		},
	};

	constructor(
		private readonly repo: string,
		private readonly view: StagingActionsView,
	) {}

	get busy(): ReadonlySet<string> {
		return this.#busy;
	}

	#stageFile(path: FileKey): Promise<void> {
		return this.#change(
			[path],
			STAGING,
			"Could not stage the files",
			async () => {
				await safeInvoke("stage_file", {
					path: this.repo,
					filePath: gitPathArgument(path),
				});
				this.view.onadvance(path, "unstaged");
				this.view.tree.move(path, "unstaged", "stage");
			},
		);
	}

	#unstageFile(path: FileKey): Promise<void> {
		return this.#change(
			[path],
			UNSTAGING,
			"Could not unstage the files",
			async () => {
				await safeInvoke("unstage_file", {
					path: this.repo,
					filePath: gitPathArgument(path),
				});
				this.view.onadvance(path, "staged");
				this.view.tree.move(path, "staged", "unstage");
			},
		);
	}

	#stage(files: readonly FileStatus[]): Promise<void> {
		const paths = files.map(fileKey);
		return this.#change(paths, STAGING, "Could not stage the files", () =>
			safeInvoke("stage_files", {
				path: this.repo,
				filePaths: paths.map(gitPathArgument),
			}),
		);
	}

	#unstage(files: readonly FileStatus[]): Promise<void> {
		const paths = files.map(fileKey);
		return this.#change(paths, UNSTAGING, "Could not unstage the files", () =>
			safeInvoke("unstage_files", {
				path: this.repo,
				filePaths: paths.map(gitPathArgument),
			}),
		);
	}

	stageAll(): Promise<void> {
		const matches = this.view.lists.unstaged.matches;
		if (this.view.lists.query) return this.#stage(matches);

		return this.#change(
			matches.map(fileKey),
			STAGING,
			"Could not stage all the files",
			() => safeInvoke("stage_all", { path: this.repo }),
		);
	}

	unstageAll(): Promise<void> {
		const matches = this.view.lists.staged.matches;
		if (this.view.lists.query) return this.#unstage(matches);

		return this.#change(
			matches.map(fileKey),
			UNSTAGING,
			"Could not unstage all the files",
			() => safeInvoke("unstage_all", { path: this.repo }),
		);
	}

	resolveAll(): Promise<void> {
		return this.#resolve(this.view.lists.conflicted.matches);
	}

	async discardFile(file: FileStatus): Promise<void> {
		const path = fileKey(file);
		const name = displayPath(path);
		const agreed = await confirmFileDiscard({
			name,
			untracked: isUntracked(file),
		});
		if (!agreed) return;

		await this.#change(
			[path],
			DISCARD,
			"Could not discard the changes",
			async () => {
				await safeInvoke("discard_file", {
					path: this.repo,
					filePath: gitPathArgument(path),
				});
				this.view.onadvance(path, "unstaged");
				this.view.tree.move(path, "unstaged", "discard");
				showToast(`Discarded ${name}`, "success");
			},
		);
	}

	async discardFolder(
		directory: FileKey,
		files: readonly FileStatus[],
	): Promise<void> {
		const name = `${displayPath(directory)}/`;
		const count = plural(files.length, "file");
		const scope = this.view.lists.query
			? `changes to the ${count} matching the filter in ${name}`
			: `all changes in ${name} (${count})`;
		const agreed = await ask(`Discard ${scope}? ${cannotBeUndone(files)}`, {
			title: "Discard Directory Changes",
			kind: "warning",
			okLabel: this.view.lists.bulkLabel("Discard", files.length, "Discard"),
		});
		if (!agreed) return;

		const paths = files.map(fileKey);
		await this.#change(
			paths,
			DISCARD,
			"Could not discard the changes",
			async () => {
				await safeInvoke("discard_files", {
					path: this.repo,
					filePaths: paths.map(gitPathArgument),
				});
				showToast(`Discarded ${count} in ${name}`, "success");
			},
		);
	}

	async discardAll(): Promise<void> {
		const lists = this.view.lists;
		const files = lists.unstaged.matches;
		const filtered = lists.query !== "";
		const count = plural(files.length, "file");
		const agreed = await ask(
			`Discard all changes to ${count}${filtered ? " matching the filter" : ""}? ${cannotBeUndone(files)}`,
			{
				title: filtered ? "Discard Matching Changes" : "Discard All Changes",
				kind: "warning",
				okLabel: lists.bulkLabel("Discard", files.length, "Discard All"),
			},
		);
		if (!agreed) return;

		const paths = files.map(fileKey);
		await this.#change(
			paths,
			DISCARD,
			"Could not discard all the changes",
			async () => {
				await safeInvoke("discard_all", {
					path: this.repo,
					filePaths: paths.map(gitPathArgument),
				});
				showToast(
					filtered
						? `Discarded changes to ${count}`
						: `Discarded all changes (${count})`,
					"success",
				);
			},
		);
	}

	#resolveFile(path: FileKey): Promise<void> {
		return this.#change(
			[path],
			STAGING,
			"Could not stage the files",
			async () => {
				const { conflicts, tree } = this.view;
				const resolved = await conflicts.markResolved(
					[path],
					"Could not stage the files",
				);
				if (!resolved) return;

				this.view.onadvance(path, "conflicted");
				tree.move(path, "conflicted", "stage");
			},
		);
	}

	#resolve(files: readonly FileStatus[]): Promise<void> {
		const paths = files.map(fileKey);
		return this.#change(
			paths,
			STAGING,
			"Could not mark the files resolved",
			() =>
				this.view.conflicts.markResolved(
					paths,
					"Could not mark the files resolved",
				),
		);
	}

	offersSides(path: FileKey): Promise<boolean> {
		return this.view.conflicts.offersSides(path);
	}

	async takeSide(path: FileKey, side: MergeSide): Promise<void> {
		const taken = await this.view.conflicts.takeSide(path, side);
		if (!taken) return;

		this.view.onadvance(path, "conflicted");
		await this.view.tree.refresh();
	}

	async #change(
		paths: readonly FileKey[],
		write: Write,
		failure: CouldNot,
		change: () => Promise<unknown>,
	): Promise<void> {
		this.#busy = new Set([...this.#busy, ...paths]);
		try {
			await change();
		} catch (error) {
			reportWriteFailure(this.#unconfirmed, {
				repoPath: this.repo,
				write,
				rejection: error,
				fallback: failure,
			});
		}
		await this.view.tree.refresh();
		const done = new Set<string>(paths);
		this.#busy = new Set(
			Array.from(this.#busy).filter((path) => !done.has(path)),
		);
	}
}

function cannotBeUndone(files: readonly FileStatus[]): string {
	const untracked = files.filter(isUntracked).length;
	if (untracked === 0) return "This cannot be undone.";

	return `This deletes ${plural(untracked, "untracked file")} and cannot be undone.`;
}
