import { untrack } from "svelte";
import type { FlatRow } from "./flatten-tree.js";

interface FileListCursorView {
	rows(): readonly FlatRow[];
	treeMode(): boolean;
	/** The file open beside the list. */
	selectedPath(): string | null;
	/** Scrolls a row into sight. */
	reveal(row: number): void;
}

/** The selection as the cursor last followed it. */
interface Followed {
	readonly path: string | null;
	readonly index: number;
	readonly treeMode: boolean;
}

/** The row of a file list that the arrow keys move from. It goes to the file
 *  that opens beside the list and stays on its row as the rows around it
 *  change. Construct during component initialisation. */
export class FileListCursor {
	#index = $state(0);
	/** The row the cursor was put on, or null while it only counts from the
	 *  top. */
	#path: string | null = null;
	#followed: Followed | undefined;
	/** The selection that a change to come must not scroll to. */
	#leftInPlace: string | null = null;

	constructor(private readonly view: FileListCursorView) {
		this.#restartWithMode();
		this.#followSelection();
		this.#followRows();
	}

	get index(): number {
		return this.#index;
	}

	get row(): FlatRow | undefined {
		return this.view.rows()[this.#index];
	}

	place(index: number): void {
		this.#index = index;
		this.#path = this.row?.node.path ?? null;
	}

	/** Moves by a number of rows, no further than either end. */
	move(by: number): void {
		const last = this.view.rows().length - 1;
		this.place(Math.min(Math.max(this.#index + by, 0), last));
	}

	/** Moves to the folder a row is in. */
	moveToParent({ parentPath }: FlatRow): void {
		const parent = this.view
			.rows()
			.findIndex(
				(row) => row.type === "directory" && row.node.path === parentPath,
			);
		if (parent >= 0) this.place(parent);
	}

	/** Goes back to the selected file once the rows change. */
	followSelectionAgain(): void {
		this.#followed = undefined;
	}

	/** Keeps the next change of the rows from scrolling to the selected file. A
	 *  bulk action can put it below the viewport, and revealing it would also
	 *  scroll the toolbar away in commit details. */
	leaveSelectionInPlace(): void {
		this.#leftInPlace = this.view.selectedPath();
	}

	#restartWithMode(): void {
		let shown = this.view.treeMode();
		$effect(() => {
			const treeMode = this.view.treeMode();
			if (treeMode === shown) return;

			shown = treeMode;
			this.#index = 0;
			this.#path = null;
		});
	}

	#followSelection(): void {
		$effect(() => {
			const path = this.view.selectedPath();
			const treeMode = this.view.treeMode();
			const index = this.view
				.rows()
				.findIndex((row) => row.type === "file" && row.node.path === path);
			const inPlace = path === this.#leftInPlace;
			this.#leftInPlace = null;

			// An action in a sibling tree can recalculate this list without moving
			// the row.
			const last = this.#followed;
			this.#followed = { path, index, treeMode };
			const moved =
				last?.path !== path ||
				last.index !== index ||
				last.treeMode !== treeMode;
			if (!moved || index < 0) return;

			untrack(() => {
				this.place(index);
				if (!inPlace) this.view.reveal(index);
			});
		});
	}

	#followRows(): void {
		$effect(() => {
			const rows = this.view.rows();
			untrack(() => {
				const kept = rows.findIndex((row) => row.node.path === this.#path);
				const last = Math.max(0, rows.length - 1);
				this.#index = kept >= 0 ? kept : Math.min(this.#index, last);
			});
		});
	}
}
