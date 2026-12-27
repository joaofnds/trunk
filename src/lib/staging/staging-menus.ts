import type { FileStatus } from "../command-replies.js";
import { sidesOf } from "../files/diff-sides.js";
import { copyEntry, pathMenuEntriesOf } from "../files/file-menu.js";
import { displayPath, type FileKey, fileKey } from "../files/file-status.js";
import { type ShownFile, shownFileOf } from "../files/shown-file.js";
import { type MenuGroup, type MenuOpener, popupMenu } from "../native-menu.js";
import { isUntracked } from "./file-discard.js";
import type { StagingActions } from "./staging-actions.svelte.js";
import type { StagingLists } from "./staging-lists.svelte.js";
import type { StagingSection, StagingSide } from "./working-tree-file.js";

interface StagingMenusView {
	readonly lists: StagingLists;
	readonly actions: StagingActions;
	onselect(path: FileKey, section: StagingSection): void;
	onfilehistory(shown: ShownFile): void;
}

export class StagingMenus {
	constructor(
		private readonly repo: string,
		private readonly view: StagingMenusView,
	) {}

	async openFile(
		section: StagingSection,
		file: FileStatus,
		opener: MenuOpener,
	): Promise<void> {
		const groups =
			section === "conflicted"
				? await this.#ofConflict(fileKey(file))
				: this.#ofFile(section, file);

		await popupMenu(groups, opener);
	}

	openFolder(
		section: StagingSection,
		directory: FileKey,
		opener: MenuOpener,
	): Promise<void> {
		return popupMenu(
			[this.#copies(directory), this.#ofFolder(section, directory)],
			opener,
		);
	}

	async #ofConflict(path: FileKey): Promise<MenuGroup[]> {
		const actions = this.view.actions;
		const enabled = await actions.offersSides(path);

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

	#ofFile(section: StagingSide, file: FileStatus): MenuGroup[] {
		const actions = this.view.actions;
		const path = fileKey(file);
		const row = actions.ofRows[section];
		const move = { text: `${row.verb} File`, action: () => row.file(path) };
		if (section === "staged") {
			return [
				[
					...this.#history(section, file),
					...this.#copies(path, file.old_path ?? null),
				],
				[move],
			];
		}

		return [
			[...this.#history(section, file), ...this.#copies(path)],
			[
				move,
				{
					text: isUntracked(file) ? "Delete File" : "Discard Changes",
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

		const row = actions.ofRows[section];
		const move = { text: label(row.verb), action: () => row.folder(files) };
		if (section !== "unstaged") return [move];

		return [
			move,
			{
				text: label("Discard"),
				action: () => actions.discardFolder(directory, files),
			},
		];
	}

	/** A name the diff cannot show still lists its history. */
	#history(section: StagingSide, file: FileStatus): MenuGroup {
		const sides = sidesOf({ kind: section, commit: null });
		const shown = shownFileOf(sides, file, { ofCommit: false });
		if (shown === null) return [];

		return [
			{
				text: "Show File History",
				action: () => {
					const previews = !file.path_bytes && !file.old_path_bytes;
					if (previews) this.view.onselect(fileKey(file), section);
					this.view.onfilehistory(shown);
				},
			},
		];
	}

	#copies(path: FileKey, oldPath: string | null = null): MenuGroup {
		return pathMenuEntriesOf({
			repoPath: this.repo,
			path: displayPath(path),
			oldPath,
		}).map(copyEntry);
	}
}
