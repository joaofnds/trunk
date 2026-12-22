import { onMount } from "svelte";
import { MESSAGE_FLOOR } from "./column-widths.js";
import { COLUMN_PADDING_X } from "./graph-constants.js";
import { loadedPreference } from "./loaded-preference.svelte.js";
import { popupMenu } from "./native-menu.js";
import { followDrag } from "./pointer-drag.js";
import {
	DEFAULT_REBASE_VISIBILITY,
	DEFAULT_REBASE_WIDTHS,
	getRebaseColumnVisibility,
	getRebaseColumnWidths,
	type RebaseColumnWidths,
	setRebaseColumnVisibility,
	setRebaseColumnWidths,
} from "./store.js";
import { measureTextWidth, type TextFont } from "./text-measure.js";
import { showToast } from "./toast.svelte.js";

type Column = keyof RebaseColumnWidths;

/** The columns the user sizes and hides, in the order they are drawn. */
const COLUMNS: readonly { readonly column: Column; readonly label: string }[] =
	[
		{ column: "sha", label: "SHA" },
		{ column: "author", label: "Author" },
		{ column: "date", label: "Date" },
	];
const WIDEST: RebaseColumnWidths = { sha: 120, author: 400, date: 400 };
const HEADER_FONT: TextFont = { family: "sans", weight: 400, sizePx: 11 };

/** The rebase plan's columns, as the user left them. Construct during
 *  component initialisation. */
export class RebaseColumns {
	readonly #widths = loadedPreference(DEFAULT_REBASE_WIDTHS);
	readonly #visibility = loadedPreference(DEFAULT_REBASE_VISIBILITY);
	readonly #floors: RebaseColumnWidths = $derived.by(() => ({
		sha: headerWidth("SHA"),
		author: headerWidth("Author"),
		date: headerWidth("Date"),
	}));

	readonly shown = $derived.by(() =>
		COLUMNS.filter(({ column }) => this.shows(column)),
	);

	/** The grid tracks of the header and of each row. */
	readonly tracks: string = $derived.by(() => {
		const floors = this.shown.reduce(
			(sum, { column }) => sum + this.floor(column),
			0,
		);
		const room = `100% - var(--rebase-action-width) - ${floors}px`;
		return [
			"var(--rebase-action-width)",
			`minmax(clamp(0px, ${room}, ${MESSAGE_FLOOR}px), 1fr)`,
			...this.shown.map(
				({ column }) =>
					`minmax(${this.floor(column)}px, ${this.width(column)}px)`,
			),
		].join(" ");
	});

	constructor() {
		onMount(() => {
			this.#widths.load(getRebaseColumnWidths, reportUnread);
			this.#visibility.load(getRebaseColumnVisibility, reportUnread);
		});
	}

	shows(column: Column): boolean {
		return this.#visibility.value[column];
	}

	width(column: Column): number {
		return this.#widths.value[column];
	}

	/** The narrowest it goes, which keeps its name whole. */
	floor(column: Column): number {
		return this.#floors[column];
	}

	ceiling(column: Column): number {
		return WIDEST[column];
	}

	/** Moves its leading edge right by a key's step. */
	step(column: Column, delta: number): void {
		const before = this.width(column);
		this.#resize(column, before - delta);
		if (this.width(column) !== before) this.#saveWidths();
	}

	/** Moves its leading edge with the pointer, from a press to its release. */
	drag(column: Column, press: MouseEvent): void {
		const from = this.width(column);
		followDrag(
			press,
			({ clientX }) => this.#resize(column, from + press.clientX - clientX),
			() => this.#saveWidths(),
		);
	}

	/** Offers which columns to show. */
	openMenu(): Promise<void> {
		return popupMenu([
			COLUMNS.map(({ column, label }) => ({
				text: label,
				checked: this.shows(column),
				action: () => this.#toggle(column),
			})),
		]);
	}

	#toggle(column: Column): void {
		this.#visibility.change((visibility) => ({
			...visibility,
			[column]: !visibility[column],
		}));
		void this.#visibility.save(setRebaseColumnVisibility, reportUnsaved);
	}

	#resize(column: Column, to: number): void {
		const width = Math.max(this.floor(column), Math.min(WIDEST[column], to));
		this.#widths.change((widths) => ({ ...widths, [column]: width }));
	}

	#saveWidths(): void {
		void this.#widths.save(setRebaseColumnWidths, reportUnsaved);
	}
}

function headerWidth(label: string): number {
	return measureTextWidth(label, HEADER_FONT) + 2 * COLUMN_PADDING_X;
}

function reportUnsaved(): void {
	showToast("Could not save the rebase editor's columns", "error");
}

function reportUnread(): void {
	showToast("Could not load the rebase editor's columns", "error");
}
