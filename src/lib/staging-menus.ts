import type { FileStatus } from "./command-replies.js";
import { copyEntry, fileMenuPosition, pathMenuEntriesOf } from "./file-menu.js";
import { displayPath, fileKey } from "./file-status.js";
import { type MenuGroup, popupMenu } from "./native-menu.js";
import { type DiffSides, type ShownFile, shownFileOf } from "./shown-file.js";
import type { StagingActions } from "./staging-actions.svelte.js";
import type { StagingLists } from "./staging-lists.svelte.js";
import type { StagingSection, StagingSide } from "./working-tree-file.js";

interface StagingMenusView {
	readonly lists: StagingLists;
	readonly actions: StagingActions;
	/** Opens a file's diff. */
	onselect(path: string, section: StagingSection): void;
	onfilehistory(shown: ShownFile): void;
}

/** The versions each list's diff sets side by side, so a file's history is
 *  pressed on the side its diff would name. */
const SIDES: Record<StagingSide, DiffSides> = {
	unstaged: { before: { type: "index" }, after: { type: "workingTree" } },
	staged: { before: { type: "head" }, after: { type: "index" } },
};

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
		directory: string,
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

	#ofFolder(section: StagingSection, directory: string): MenuGroup {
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
		const shown = shownFileOf(SIDES[section], file, { ofCommit: false });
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

	#copies(path: string, oldPath: string | null = null): MenuGroup {
		return pathMenuEntriesOf(this.repo, displayPath(path), oldPath).map(
			copyEntry,
		);
	}
}
