import type { FileStatus, WorkingTreeStatus } from "../command-replies.js";
import { buildTree, collectFilePaths } from "../files/build-tree.js";
import {
	displayPath,
	type FileKey,
	fileKey,
	listsSameFiles,
	pathKey,
} from "../files/file-status.js";
import type { MergePicksStore } from "../merge/merge-picks.js";
import { showToast } from "../toast.svelte.js";
import type {
	StagingAction,
	StagingActionCompletion,
	StagingFile,
	StagingSection,
	StagingSide,
} from "./working-tree-file.js";

export interface StagingList {
	/** The files `section` lists, or undefined while they are being read. */
	filteredFiles(section: StagingSection): FileStatus[] | undefined;
	optimisticMove(
		path: FileKey,
		from: StagingSection,
		action: StagingAction,
	): void;
	refreshStatusOrReport(): Promise<void>;
}

/** The file on show from the lists, with what it is read into. */
interface OpenStagingFile {
	readonly selected: StagingFile | null;
	/** Names `file` as the one on show, with nothing read of it yet. */
	select(file: StagingFile): void;
	open(file: StagingFile): Promise<void>;
	reload(): Promise<void>;
	close(): void;
}

interface StagingSelectionView {
	readonly diff: OpenStagingFile;
	readonly mergePicks: MergePicksStore;
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly treeView: () => boolean;
	readonly list: () => StagingList | null;
	/** Counts the changed files again. */
	readonly recount: () => Promise<void>;
	/** Brings the file about to open into view. */
	readonly onopen: () => void;
	/** Told that an action changed the working tree. */
	readonly onaction: () => void;
	/** Told that an action left the open file open, which is about to be read. */
	readonly onreload: () => void;
	/** Whether the open file still holds the window, asked after a wait. */
	readonly inFront: () => () => boolean;
}

/** The file opened from the staging panel, kept in step with its lists. */
export class StagingSelection {
	#status = $state.raw<WorkingTreeStatus | null>(null);
	/** The conflicted files with a merge draft that no list shows any more. */
	readonly unlistedDrafts = $derived.by(() => this.#unlistedDrafts());

	constructor(private readonly view: StagingSelectionView) {}

	/** Every read of the status passes through here, the ones that follow an
	 *  abort, a skip or a Continue included, so the open file is checked against
	 *  each. */
	follow(status: WorkingTreeStatus) {
		// The first status is read beside the counts. Staging and discarding are
		// not reported as a change of the repository, so without a recount the
		// graph's row keeps the old counts until the watcher sees them.
		const moved =
			this.#status !== null && !listsSameFiles(this.#status, status);
		this.#status = status;
		if (moved) void this.view.recount();

		this.#keepListed(status);
	}

	async open(path: FileKey, kind: StagingSection) {
		if (!this.#canPreview(path, kind)) {
			showToast(
				kind === "conflicted"
					? "Resolve filenames containing non-UTF-8 bytes with Git in the terminal."
					: "Working-tree previews require UTF-8 filenames. Stage, unstage or discard this file from the file list.",
				"error",
			);
			return;
		}

		this.view.onopen();
		const open = this.view.diff.selected;
		if (open?.path === path && open.kind === kind) return;

		await this.view.diff.open({ path, kind });
	}

	/** Opens the file listed after `path`, once an action takes it off the list. */
	advanceFrom(path: FileKey, section: StagingSection) {
		const next = this.#neighborOf(path, section);
		// The last file of the unstaged or staged list stays open, and the status
		// that follows the action carries it into the other list, or closes it when
		// it left both. A resolved conflict has no other list to go to.
		if (next !== null) void this.open(next, section);
		else if (section === "conflicted" || this.#status === null)
			this.view.diff.close();
	}

	advanceFromResolved() {
		const open = this.view.diff.selected;
		if (open !== null) this.advanceFrom(open.path, "conflicted");
	}

	beginAction(path: FileKey, side: StagingSide): StagingActionCompletion {
		const source = this.view.diff.selected;
		const repository = this.view.repository();
		const inFront = this.view.inFront();
		const isCurrent = () =>
			inFront() &&
			this.view.diff.selected === source &&
			source?.path === path &&
			source.kind === side;

		return {
			isCurrent,
			complete: async (emptiedBy) => {
				if (repository === null || repository !== this.view.repository())
					return;

				this.view.onaction();
				await this.#completeAction({
					path,
					side,
					emptiedBy: isCurrent() ? emptiedBy : undefined,
				});
			},
		};
	}

	async #completeAction({
		path,
		side,
		emptiedBy,
	}: {
		readonly path: FileKey;
		readonly side: StagingSide;
		/** The action that left `path` nothing to show, which moves on from it. */
		readonly emptiedBy: StagingAction | undefined;
	}) {
		const { diff } = this.view;
		const list = this.view.list();
		let reload: Promise<void> | undefined;
		if (emptiedBy !== undefined) {
			this.advanceFrom(path, side);
			list?.optimisticMove(path, side, emptiedBy);
		} else if (
			diff.selected?.path === path &&
			diff.selected.kind !== "conflicted"
		) {
			this.view.onreload();
			reload = diff.reload();
		}

		await Promise.all([
			reload,
			list ? list.refreshStatusOrReport() : this.view.recount(),
		]);
	}

	// A bulk action, a commit or a terminal can move the open file out of the list
	// it was opened from. An unstaged or staged file follows itself into the other
	// list, and closes when it left both.
	#keepListed(status: WorkingTreeStatus) {
		const { diff } = this.view;
		const open = diff.selected;
		if (open === null) return;

		const listed = (kind: StagingSection) =>
			status[kind].some((file) => fileKey(file) === open.path);
		if (listed(open.kind)) return;

		if (open.kind === "conflicted") {
			if (!this.#holdsDraft(open.path)) diff.close();
			return;
		}

		const other = open.kind === "unstaged" ? "staged" : "unstaged";
		if (!listed(other)) {
			diff.close();
			return;
		}

		diff.select({ path: open.path, kind: other });
		void diff.reload();
	}

	#holdsDraft(path: FileKey): boolean {
		const { mergePicks } = this.view;
		const repo = this.view.repository();
		if (repo === null) return false;

		const place = { repo, path };
		return (
			mergePicks.draftText(place) !== undefined || mergePicks.isSaving(place)
		);
	}

	#canPreview(path: FileKey, kind: StagingSection): boolean {
		const listed = this.#status?.[kind].find((file) => fileKey(file) === path);

		return displayPath(path) === path && !listed?.old_path_bytes;
	}

	/** The file after `path` in the order the list draws, or the one before it at
	 *  the end. */
	#neighborOf(path: FileKey, section: StagingSection): FileKey | null {
		if (this.#status === null) return null;

		const files =
			this.view.list()?.filteredFiles(section) ?? this.#status[section];
		const paths = this.view.treeView()
			? collectFilePaths(buildTree(files))
			: files.map(fileKey);
		const index = paths.indexOf(path);
		if (index < 0) return null;

		return paths[index + 1] ?? paths[index - 1] ?? null;
	}

	#unlistedDrafts(): FileKey[] {
		const repo = this.view.repository();
		if (repo === null || this.#status === null) return [];

		const { mergePicks } = this.view;
		const conflicted = new Set(
			this.#status.conflicted.map((file) => file.path),
		);
		return mergePicks
			.draftPaths(repo)
			.filter(
				(path) => !conflicted.has(path) && !mergePicks.isSaving({ repo, path }),
			)
			.map((path) => pathKey(path));
	}
}
