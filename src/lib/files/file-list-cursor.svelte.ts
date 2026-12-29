import { untrack } from "svelte";
import type { FileKey } from "./file-status.js";
import type { FlatRow } from "./flatten-tree.js";

interface FileListCursorView {
	rows(): readonly FlatRow[];
	indexShowing(path: FileKey | null): number;
	treeMode(): boolean;
	selectedPath(): FileKey | null;
	reveal(row: number): void;
}

/** The cursor goes to the file that opens beside the list and stays on its row
 *  as the rows around it change. The list scrolls to that file as it opens and
 *  never again, so folding or switching the view moves nothing on screen. */
export class FileListCursor {
	#index = $state(0);
	/** Null while the cursor only counts from the top. */
	#path: FileKey | null = null;
	#onSelection = true;
	#selected: FileKey | null = null;
	#revealed: FileKey | null = null;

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
		this.#onSelection = this.#path === this.view.selectedPath();
	}

	move(by: number): void {
		const last = this.view.rows().length - 1;
		this.place(Math.min(Math.max(this.#index + by, 0), last));
	}

	moveToParent({ parentPath }: FlatRow): void {
		const parent = this.view
			.rows()
			.findIndex(
				(row) => row.type === "directory" && row.node.path === parentPath,
			);
		if (parent >= 0) this.place(parent);
	}

	followSelectionAgain(): void {
		this.#onSelection = true;
	}

	#restartWithMode(): void {
		let shown = this.view.treeMode();
		$effect(() => {
			const treeMode = this.view.treeMode();
			if (treeMode === shown) return;

			shown = treeMode;
			this.#index = 0;
			this.#path = null;
			this.#onSelection = true;
		});
	}

	#followSelection(): void {
		$effect(() => {
			const path = this.view.selectedPath();
			const index = this.view.indexShowing(path);
			if (path !== this.#selected) {
				this.#selected = path;
				this.#revealed = null;
				this.#onSelection = true;
			}
			if (index < 0 || !this.#onSelection) return;

			untrack(() => {
				this.place(index);
				this.#onSelection = true;
				if (this.#revealed === path) return;

				this.#revealed = path;
				this.view.reveal(index);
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
