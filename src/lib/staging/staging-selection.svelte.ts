import type { FileStatus } from "../command-replies.js";
import { buildTree, collectFilePaths } from "../files/build-tree.js";
import {
	displayPath,
	type FileKey,
	fileKey,
	pathKey,
} from "../files/file-status.js";
import type { MergePicksStore } from "../merge/merge-picks.js";
import { showToast } from "../toast.svelte.js";
import type { WorkingTree } from "./working-tree.svelte.js";
import type {
	StagingAction,
	StagingActionCompletion,
	StagingFile,
	StagingSection,
	StagingSide,
} from "./working-tree-file.js";

interface OpenStagingFile {
	readonly selected: StagingFile | null;
	select(file: StagingFile): void;
	open(file: StagingFile): Promise<void>;
	reload(): Promise<void>;
	close(): void;
}

interface StagingSelectionView {
	readonly tree: WorkingTree;
	readonly diff: OpenStagingFile;
	readonly mergePicks: MergePicksStore;
	readonly repository: () => string | null;
	readonly treeView: () => boolean;
	/** The files the user's filter leaves in `section`, or null while no panel
	 *  lists any. */
	readonly filtered: (section: StagingSection) => readonly FileStatus[] | null;
	readonly onopen: () => void;
	readonly onaction: () => void;
	readonly onreload: () => void;
	readonly inFront: () => () => boolean;
}

export class StagingSelection {
	readonly unlistedDrafts = $derived.by(() => this.#unlistedDrafts());

	constructor(private readonly view: StagingSelectionView) {}

	/** Shows the open file from the section that lists it now, or closes it when
	 *  none does. A bulk action, a commit or a terminal can move it out of the
	 *  one it was opened from. */
	keepListed() {
		const diff = this.view.diff;
		const open = diff.selected;
		if (open === null || this.#lists(open)) return;

		if (open.kind === "conflicted") {
			if (!this.#holdsDraft(open.path)) diff.close();
			return;
		}

		const moved: StagingFile = {
			path: open.path,
			kind: open.kind === "unstaged" ? "staged" : "unstaged",
		};
		if (!this.#lists(moved)) {
			diff.close();
			return;
		}

		diff.select(moved);
		void diff.reload();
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

	/** Opens the file beside `path` once it leaves `section`, unless the user has
	 *  opened another since. */
	advanceFrom(path: FileKey, section: StagingSection) {
		const open = this.view.diff.selected;
		if (open?.path !== path || open.kind !== section) return;

		const next = this.#neighborOf(path, section);
		// The last file of the unstaged or staged list stays open, and the status
		// that follows the action carries it into the other list, or closes it when
		// it left both. A resolved conflict has no other list to go to.
		if (next !== null) {
			void this.open(next, section);
		} else if (section === "conflicted" || !this.view.tree.known) {
			this.view.diff.close();
		}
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
				if (repository === null || repository !== this.view.repository()) {
					return;
				}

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
		readonly emptiedBy: StagingAction | undefined;
	}) {
		const { diff, tree } = this.view;
		let reload: Promise<void> | undefined;
		if (emptiedBy !== undefined) {
			this.advanceFrom(path, side);
			tree.move(path, side, emptiedBy);
		} else if (
			diff.selected?.path === path &&
			diff.selected.kind !== "conflicted"
		) {
			this.view.onreload();
			reload = diff.reload();
		}

		await Promise.all([reload, tree.refresh()]);
	}

	#lists({ path, kind }: StagingFile): boolean {
		return this.view.tree.files(kind).some((file) => fileKey(file) === path);
	}

	#holdsDraft(path: FileKey): boolean {
		const repo = this.view.repository();
		if (repo === null) return false;

		const place = { repo, path };
		return (
			this.view.mergePicks.draftText(place) !== undefined ||
			this.view.mergePicks.isSaving(place)
		);
	}

	#canPreview(path: FileKey, kind: StagingSection): boolean {
		const listed = this.view.tree
			.files(kind)
			.find((file) => fileKey(file) === path);

		return displayPath(path) === path && !listed?.old_path_bytes;
	}

	#neighborOf(path: FileKey, section: StagingSection): FileKey | null {
		const files = this.view.filtered(section) ?? this.view.tree.files(section);
		const paths = this.view.treeView()
			? collectFilePaths(buildTree(files))
			: files.map(fileKey);
		const index = paths.indexOf(path);
		if (index < 0) return null;

		return paths[index + 1] ?? paths[index - 1] ?? null;
	}

	#unlistedDrafts(): FileKey[] {
		const { tree, mergePicks } = this.view;
		const repo = this.view.repository();
		if (repo === null || !tree.known) return [];

		const conflicted = new Set(
			tree.files("conflicted").map((file) => file.path),
		);
		return mergePicks
			.draftPaths(repo)
			.filter(
				(path) => !conflicted.has(path) && !mergePicks.isSaving({ repo, path }),
			)
			.map((path) => pathKey(path));
	}
}
