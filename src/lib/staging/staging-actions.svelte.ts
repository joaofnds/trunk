import type { FileStatus } from "../command-replies.js";
import { ask } from "../dialog.js";
import {
	displayPath,
	type FileKey,
	fileKey,
	gitPathArgument,
} from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import {
	DISCARD,
	machineConnections,
	reportWriteFailure,
	STAGING,
	UNSTAGING,
	type Write,
} from "../machines/machine-connections.svelte.js";
import type { ConflictedFiles } from "../merge/conflicted-files.js";
import type { MergeSide } from "../merge/merge-side-rows.js";
import { plural } from "../plural.js";
import { showToast } from "../toast.svelte.js";
import type { StagingLists } from "./staging-lists.svelte.js";
import type { WorkingTree } from "./working-tree.svelte.js";
import type { StagingSection } from "./working-tree-file.js";

interface StagingActionsView {
	readonly tree: WorkingTree;
	readonly lists: StagingLists;
	readonly conflicts: ConflictedFiles;
	/** Told that an action takes a file off the list it was in. */
	onadvance(path: FileKey, from: StagingSection): void;
}

/** What the panel does to its files. Each is busy from the press until the
 *  status is read back, so the press shows it was taken and no other action on
 *  the file races it. Construct during component initialisation. */
export class StagingActions {
	#busy = $state.raw<ReadonlySet<string>>(new Set());
	readonly #connections = machineConnections();

	constructor(
		private readonly repo: string,
		private readonly view: StagingActionsView,
	) {}

	/** The keys of the files an action is under way on. */
	get busy(): ReadonlySet<string> {
		return this.#busy;
	}

	stageFile(path: FileKey): Promise<void> {
		return this.#change([path], STAGING, "Stage failed", async () => {
			await safeInvoke("stage_file", {
				path: this.repo,
				filePath: gitPathArgument(path),
			});
			this.view.onadvance(path, "unstaged");
			this.view.tree.move(path, "unstaged", "stage");
		});
	}

	unstageFile(path: FileKey): Promise<void> {
		return this.#change([path], UNSTAGING, "Unstage failed", async () => {
			await safeInvoke("unstage_file", {
				path: this.repo,
				filePath: gitPathArgument(path),
			});
			this.view.onadvance(path, "staged");
			this.view.tree.move(path, "staged", "unstage");
		});
	}

	stage(files: readonly FileStatus[]): Promise<void> {
		const paths = files.map(fileKey);
		return this.#change(paths, STAGING, "Stage failed", () =>
			safeInvoke("stage_files", {
				path: this.repo,
				filePaths: paths.map(gitPathArgument),
			}),
		);
	}

	unstage(files: readonly FileStatus[]): Promise<void> {
		const paths = files.map(fileKey);
		return this.#change(paths, UNSTAGING, "Unstage failed", () =>
			safeInvoke("unstage_files", {
				path: this.repo,
				filePaths: paths.map(gitPathArgument),
			}),
		);
	}

	/** Stages every file the filter leaves. */
	stageAll(): Promise<void> {
		const { lists } = this.view;
		const { matches } = lists.unstaged;
		if (lists.query) return this.stage(matches);

		return this.#change(matches.map(fileKey), STAGING, "Stage all failed", () =>
			safeInvoke("stage_all", { path: this.repo }),
		);
	}

	/** Unstages every file the filter leaves. */
	unstageAll(): Promise<void> {
		const { lists } = this.view;
		const { matches } = lists.staged;
		if (lists.query) return this.unstage(matches);

		return this.#change(
			matches.map(fileKey),
			UNSTAGING,
			"Unstage all failed",
			() => safeInvoke("unstage_all", { path: this.repo }),
		);
	}

	async discardFile(file: FileStatus): Promise<void> {
		const path = fileKey(file);
		const name = displayPath(path);
		const untracked = file.status === "New";
		const agreed = await ask(
			untracked
				? `Delete ${name}? This file is untracked and will be permanently removed. This cannot be undone.`
				: `Discard changes to ${name}? This cannot be undone.`,
			{
				title: untracked ? "Delete File" : "Discard Changes",
				kind: "warning",
				okLabel: untracked ? "Delete" : "Discard",
			},
		);
		if (!agreed) return;

		await this.#change([path], DISCARD, "Discard failed", async () => {
			await safeInvoke("discard_file", {
				path: this.repo,
				filePath: gitPathArgument(path),
			});
			this.view.onadvance(path, "unstaged");
			this.view.tree.move(path, "unstaged", "discard");
			showToast(`Discarded ${name}`, "success");
		});
	}

	async discardFolder(
		directory: FileKey,
		files: readonly FileStatus[],
	): Promise<void> {
		const { lists } = this.view;
		const name = `${displayPath(directory)}/`;
		const count = plural(files.length, "file");
		const scope = lists.query
			? `changes to the ${count} matching the filter in ${name}`
			: `all changes in ${name} (${count})`;
		const agreed = await ask(`Discard ${scope}? ${cannotBeUndone(files)}`, {
			title: "Discard Directory Changes",
			kind: "warning",
			okLabel: lists.bulkLabel("Discard", files.length, "Discard"),
		});
		if (!agreed) return;

		const paths = files.map(fileKey);
		await this.#change(paths, DISCARD, "Discard failed", async () => {
			await safeInvoke("discard_files", {
				path: this.repo,
				filePaths: paths.map(gitPathArgument),
			});
			showToast(`Discarded ${count} in ${name}`, "success");
		});
	}

	/** Discards every unstaged file the filter leaves. */
	async discardAll(): Promise<void> {
		const { lists } = this.view;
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
		await this.#change(paths, DISCARD, "Discard all failed", async () => {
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
		});
	}

	/** Stages one conflicted file as its working copy resolves it. */
	resolveFile(path: FileKey): Promise<void> {
		return this.#change([path], STAGING, "Stage failed", async () => {
			const { conflicts, tree } = this.view;
			if (!(await conflicts.markResolved([path], "Stage failed"))) return;

			this.view.onadvance(path, "conflicted");
			tree.move(path, "conflicted", "stage");
		});
	}

	/** Stages conflicted files as their working copies resolve them. */
	resolve(files: readonly FileStatus[]): Promise<void> {
		const paths = files.map(fileKey);
		return this.#change(paths, STAGING, "Resolution failed", () =>
			this.view.conflicts.markResolved(paths, "Resolution failed"),
		);
	}

	async takeSide(path: FileKey, side: MergeSide): Promise<void> {
		if (!(await this.view.conflicts.takeSide(path, side))) return;

		this.view.onadvance(path, "conflicted");
		await this.view.tree.refresh();
	}

	async #change(
		paths: readonly FileKey[],
		write: Write,
		failure: string,
		change: () => Promise<unknown>,
	): Promise<void> {
		this.#busy = new Set([...this.#busy, ...paths]);
		try {
			await change();
		} catch (rejection) {
			reportWriteFailure(this.#connections, {
				repoPath: this.repo,
				write,
				rejection,
				fallback: failure,
			});
		}
		await this.view.tree.refresh();
		const done = new Set<string>(paths);
		this.#busy = new Set([...this.#busy].filter((path) => !done.has(path)));
	}
}

function cannotBeUndone(files: readonly FileStatus[]): string {
	const untracked = files.filter(({ status }) => status === "New").length;
	if (untracked === 0) return "This cannot be undone.";
	return `This deletes ${plural(untracked, "untracked file")} and cannot be undone.`;
}
