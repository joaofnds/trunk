import { onMount } from "svelte";
import { MESSAGE_FLOOR } from "../graph/column-widths.js";
import {
	COLUMN_HEAD_FONT,
	COLUMN_PADDING_X,
} from "../graph/graph-constants.js";
import { popupMenu } from "../native-menu.js";
import { followDrag } from "../pointer-drag.js";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import { repositoryPreference } from "../settings/preferences.js";
import {
	savedBoolean,
	savedNumber,
	savedRecord,
} from "../settings/saved-values.js";
import { measureTextWidth } from "../text-measure.js";

type Column = "sha" | "author" | "date";
type Widths = Readonly<Record<Column, number>>;
type Visibility = Readonly<Record<Column, boolean>>;

const DEFAULT_WIDTHS: Widths = { sha: 80, author: 120, date: 100 };
const SETTING = "the rebase editor's columns";

function savedWidths(saved: unknown): Widths {
	const widths = savedRecord(saved);

	return {
		sha: savedNumber(widths.sha, DEFAULT_WIDTHS.sha),
		author: savedNumber(widths.author, DEFAULT_WIDTHS.author),
		date: savedNumber(widths.date, DEFAULT_WIDTHS.date),
	};
}

function savedVisibility(saved: unknown): Visibility {
	const visibility = savedRecord(saved);

	return {
		sha: savedBoolean(visibility.sha, { fallback: true }),
		author: savedBoolean(visibility.author, { fallback: true }),
		date: savedBoolean(visibility.date, { fallback: true }),
	};
}

const COLUMNS: readonly { readonly column: Column; readonly label: string }[] =
	[
		{ column: "sha", label: "SHA" },
		{ column: "author", label: "Author" },
		{ column: "date", label: "Date" },
	];
const WIDEST: Widths = { sha: 120, author: 400, date: 400 };

export class RebaseColumns {
	readonly #widths: LoadedPreference<Widths>;
	readonly #visibility: LoadedPreference<Visibility>;
	readonly #floors: Widths = $derived.by(() => ({
		sha: headerWidth("SHA"),
		author: headerWidth("Author"),
		date: headerWidth("Date"),
	}));

	readonly shown = $derived.by(() =>
		COLUMNS.filter(({ column }) => this.shows(column)),
	);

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

	constructor(repoPath: string) {
		this.#widths = new LoadedPreference(
			repositoryPreference(
				{ key: "rebase_column_widths", repoPath },
				savedWidths,
			),
			SETTING,
		);
		this.#visibility = new LoadedPreference(
			repositoryPreference(
				{ key: "rebase_column_visibility", repoPath },
				savedVisibility,
			),
			SETTING,
		);
		onMount(() => {
			void this.#widths.load();
			void this.#visibility.load();
		});
	}

	shows(column: Column): boolean {
		return this.#visibility.value[column];
	}

	width(column: Column): number {
		return this.#widths.value[column];
	}

	floor(column: Column): number {
		return this.#floors[column];
	}

	ceiling(column: Column): number {
		return WIDEST[column];
	}

	step(column: Column, delta: number): void {
		const before = this.width(column);
		this.#resize(column, before - delta);
		if (this.width(column) !== before) void this.#widths.save();
	}

	drag(column: Column, press: MouseEvent): void {
		const from = this.width(column);
		followDrag(
			press,
			({ clientX }) => this.#resize(column, from + press.clientX - clientX),
			() => void this.#widths.save(),
		);
	}

	openMenu(opener: MouseEvent): Promise<void> {
		return popupMenu(
			[
				COLUMNS.map(({ column, label }) => ({
					text: label,
					checked: this.shows(column),
					action: () => this.#toggle(column),
				})),
			],
			opener,
		);
	}

	#toggle(column: Column): void {
		this.#visibility.changeWithoutSaving((visibility) => ({
			...visibility,
			[column]: !visibility[column],
		}));
		void this.#visibility.save();
	}

	#resize(column: Column, to: number): void {
		const width = Math.max(this.floor(column), Math.min(WIDEST[column], to));
		this.#widths.changeWithoutSaving((widths) => ({
			...widths,
			[column]: width,
		}));
	}
}

function headerWidth(label: string): number {
	return measureTextWidth(label, COLUMN_HEAD_FONT) + 2 * COLUMN_PADDING_X;
}
