import { onMount } from "svelte";
import { MESSAGE_FLOOR } from "../graph/column-widths.js";
import { COLUMN_PADDING_X } from "../graph/graph-constants.js";
import { popupMenu } from "../native-menu.js";
import { followDrag } from "../pointer-drag.js";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import { preference } from "../settings/preferences.js";
import {
	savedBoolean,
	savedNumber,
	savedRecord,
} from "../settings/saved-values.js";
import { measureTextWidth, type TextFont } from "../text-measure.js";
import { showToast } from "../toast.svelte.js";

type Column = "sha" | "author" | "date";
type Widths = Readonly<Record<Column, number>>;
type Visibility = Readonly<Record<Column, boolean>>;

const DEFAULT_WIDTHS: Widths = { sha: 80, author: 120, date: 100 };
const EVERY_COLUMN: Visibility = { sha: true, author: true, date: true };

const widthsPreference = preference("rebase_column_widths", (saved): Widths => {
	const widths = savedRecord(saved);
	return {
		sha: savedNumber(widths.sha, DEFAULT_WIDTHS.sha),
		author: savedNumber(widths.author, DEFAULT_WIDTHS.author),
		date: savedNumber(widths.date, DEFAULT_WIDTHS.date),
	};
});
const visibilityPreference = preference(
	"rebase_column_visibility",
	(saved): Visibility => {
		const visibility = savedRecord(saved);
		return {
			sha: savedBoolean(visibility.sha, true),
			author: savedBoolean(visibility.author, true),
			date: savedBoolean(visibility.date, true),
		};
	},
);

/** The columns the user sizes and hides, in the order they are drawn. */
const COLUMNS: readonly { readonly column: Column; readonly label: string }[] =
	[
		{ column: "sha", label: "SHA" },
		{ column: "author", label: "Author" },
		{ column: "date", label: "Date" },
	];
const WIDEST: Widths = { sha: 120, author: 400, date: 400 };
const HEADER_FONT: TextFont = { family: "sans", weight: 400, sizePx: 11 };

/** The rebase plan's columns, as the user left them. Construct during
 *  component initialisation. */
export class RebaseColumns {
	readonly #widths = new LoadedPreference(DEFAULT_WIDTHS);
	readonly #visibility = new LoadedPreference(EVERY_COLUMN);
	readonly #floors: Widths = $derived.by(() => ({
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
			this.#widths.load(widthsPreference.read, reportUnread);
			this.#visibility.load(visibilityPreference.read, reportUnread);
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
		void this.#visibility.save(visibilityPreference.save, reportUnsaved);
	}

	#resize(column: Column, to: number): void {
		const width = Math.max(this.floor(column), Math.min(WIDEST[column], to));
		this.#widths.change((widths) => ({ ...widths, [column]: width }));
	}

	#saveWidths(): void {
		void this.#widths.save(widthsPreference.save, reportUnsaved);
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
