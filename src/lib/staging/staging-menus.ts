import type { FileStatus } from "../command-replies.js";
import { sidesOf } from "../diff/diff-sides.js";
import {
	copyEntry,
	fileMenuPosition,
	pathMenuEntriesOf,
} from "../files/file-menu.js";
import { displayPath, type FileKey, fileKey } from "../files/file-status.js";
import { type ShownFile, shownFileOf } from "../files/shown-file.js";
import { type MenuGroup, popupMenu } from "../native-menu.js";
import type { StagingSection, StagingSide } from "../repo/working-tree-file.js";
import type { StagingActions } from "./staging-actions.svelte.js";
import type { StagingLists } from "./staging-lists.svelte.js";

interface StagingMenusView {
	readonly lists: StagingLists;
	readonly actions: StagingActions;
	/** Opens a file's diff. */
	onselect(path: FileKey, section: StagingSection): void;
	onfilehistory(shown: ShownFile): void;
}

/** The menus of the files and folders the panel lists. */
export class StagingMenus {
	constructor(
		private readonly repo: string,
		private readonly view: StagingMenusView,
	) {}

	openFile(
		section: StagingSection,
		file: FileStatus,
		anchor: DOMRect | undefined,
	): Promise<void> {
		return popupMenu(this.#ofFile(section, file), fileMenuPosition(anchor));
	}

	openFolder(
		section: StagingSection,
		directory: FileKey,
		anchor: DOMRect | undefined,
	): Promise<void> {
		return popupMenu(
			[this.#copies(directory), this.#ofFolder(section, directory)],
			fileMenuPosition(anchor),
		);
	}

	#ofFile(section: StagingSection, file: FileStatus): MenuGroup[] {
		const { actions } = this.view;
		const path = fileKey(file);
		if (section === "conflicted") {
			const enabled = file.can_take_sides === true;
			return [
				[
					{
						text: "Take All Current",
						enabled,
						action: () => actions.takeSide(path, "ours"),
					},
					{
						text: "Take All Incoming",
						enabled,
						action: () => actions.takeSide(path, "theirs"),
					},
				],
				this.#copies(path),
			];
		}

		if (section === "staged")
			return [
				[
					...this.#history(section, file),
					...this.#copies(path, file.old_path ?? null),
				],
				[{ text: "Unstage File", action: () => actions.unstageFile(path) }],
			];

		return [
			[...this.#history(section, file), ...this.#copies(path)],
			[
				{ text: "Stage File", action: () => actions.stageFile(path) },
				{
					text: file.status === "New" ? "Delete File" : "Discard Changes",
					action: () => actions.discardFile(file),
				},
			],
		];
	}

	#ofFolder(section: StagingSection, directory: FileKey): MenuGroup {
		const { actions, lists } = this.view;
		const files = lists[section].under(directory);
		const label = (verb: string) =>
			lists.bulkLabel(verb, files.length, `${verb} All (${files.length})`);

		if (section === "conflicted")
			return [{ text: label("Resolve"), action: () => actions.resolve(files) }];
		if (section === "staged")
			return [{ text: label("Unstage"), action: () => actions.unstage(files) }];

		return [
			{ text: label("Stage"), action: () => actions.stage(files) },
			{
				text: label("Discard"),
				action: () => actions.discardFolder(directory, files),
			},
		];
	}

	/** Offers the file's history beside its diff. A name the diff cannot show
	 *  still lists its history. */
	#history(section: StagingSide, file: FileStatus): MenuGroup {
		const sides = sidesOf({ kind: section, commit: null });
		const shown = shownFileOf(sides, file, { ofCommit: false });
		if (shown === null) return [];

		return [
			{
				text: "Show file history",
				action: () => {
					const previews = !file.path_bytes && !file.old_path_bytes;
					if (previews) this.view.onselect(fileKey(file), section);
					this.view.onfilehistory(shown);
				},
			},
		];
	}

	#copies(path: FileKey, oldPath: string | null = null): MenuGroup {
		return pathMenuEntriesOf(this.repo, displayPath(path), oldPath).map(
			copyEntry,
		);
	}
}
