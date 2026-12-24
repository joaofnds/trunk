import type { FileDiff, Thread } from "../command-replies.js";
import { TAB_SIZE } from "../display-columns.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import { inlineSide, type LineSide } from "../files/shown-file.js";
import type {
	BlameCell,
	BlameColumn,
	ShownLine,
} from "../history/blame-column.svelte.js";
import { CreditedRow } from "../history/credited-row.svelte.js";
import type { LineAuthor } from "../history/line-author.js";
import type { LineCredit } from "../history/line-credit.svelte.js";
import { measure } from "../perf.js";
import type { DiffComposer } from "../review/composer-place.js";
import type { ThreadEditorSession } from "../review/review-editors.svelte.js";
import type { ThreadFolds } from "../review/thread-folds.svelte.js";
import type { ContentMode, ReviewFilter } from "../types.js";
import {
	buildInlineRows,
	buildSplitRows,
	countLines,
} from "./build-diff-rows.js";
import type { SideLine } from "./code-keys.js";
import type { DiffMatch } from "./diff-find.js";
import type { DiffListHandle } from "./diff-list-handle.js";
import type { DiffPreferences } from "./diff-preferences.svelte.js";
import { attachRanges } from "./diff-ranges.js";
import type { ReadingAnchor } from "./diff-reading-place.svelte.js";
import { InlineRowGeometry, SplitRowGeometry } from "./diff-row-geometry.js";
import type { DiffRowModel } from "./diff-rows.js";
import { inlineShownLines, splitShownLines } from "./shown-lines.js";
import { VirtualizedDiff } from "./virtualized-diff.svelte.js";

export interface ShownAuthors {
	readonly credit: LineCredit | null;
	readonly blame: BlameColumn | null;
	readonly open: (author: LineAuthor) => void;
	readonly openBefore?: (author: LineAuthor) => void;
}

export interface DiffLayoutProps {
	readonly fileDiffs: readonly FileDiff[];
	readonly diffKind: PanelDiffKind;
	readonly repoPath: string;
	readonly activeMatch: DiffMatch | null;
	readonly preferences: Pick<DiffPreferences, "showInvisibles" | "wordWrap">;
	readonly takesComments: boolean;
	readonly reviewFilter: ReviewFilter;
	readonly viewComments: readonly Thread[];
	readonly editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	readonly composer: DiffComposer | null;
	readonly startAt: ReadingAnchor | null;
	readonly folds: ThreadFolds;
	readonly authors: ShownAuthors;
}

export interface ShownRows {
	readonly content: ContentMode;
	readonly collapsed: ReadonlySet<string>;
	readonly fileHeaders: boolean;
}

export interface DiffLayout {
	readonly given: DiffLayoutProps;
	readonly split: boolean;
	readonly model: DiffRowModel;
	readonly view: VirtualizedDiff;
	readonly creditedRow: CreditedRow;
	/** The rendered list, or null until the code's metrics are known. */
	readonly list: DiffListHandle | null;
	readonly topRow: number;
	mounted(list: DiffListHandle | null): void;
	lineAt(row: number, half: LineSide): SideLine | undefined;
}

const NO_CELL: BlameCell = { kind: "none" };

function modelOf(
	{
		fileDiffs,
		viewComments,
		reviewFilter,
		preferences,
		composer,
	}: DiffLayoutProps,
	shown: ShownRows,
	build: typeof buildInlineRows,
): DiffRowModel {
	const model = measure("diff.buildRows", (observation) => {
		observation.attr("lines", countLines(fileDiffs));

		return build(fileDiffs, {
			...shown,
			comments: viewComments,
			reviewFilter,
			tabSize: TAB_SIZE,
			invisibles: preferences.showInvisibles,
			composer: composer?.place ?? null,
		});
	});

	return viewComments.length === 0 || reviewFilter === "none"
		? model
		: attachRanges(model);
}

function viewDeps(layout: DiffLayout, shown: () => ShownRows) {
	const { given } = layout;

	return {
		model: () => layout.model,
		wordWrap: () => given.preferences.wordWrap,
		composer: () => given.composer?.place ?? null,
		list: () => layout.list,
		startAt: () => given.startAt,
		content: () => shown().content,
	};
}

function showsBlame({ authors }: DiffLayoutProps): boolean {
	return authors.blame?.file != null;
}

function topRowOf({ given, list }: DiffLayout): number {
	return given.authors.blame?.file ? (list?.firstWholeIndex() ?? 0) : 0;
}

function inFile(
	{ given }: DiffLayout,
	path: string,
	shown: ShownLine | null,
): SideLine | undefined {
	const file = given.fileDiffs.find((diff) => diff.path === path);
	return shown && file ? { file, ...shown } : undefined;
}

export function isCredited(
	layout: DiffLayout,
	row: number,
	half: LineSide,
): boolean {
	const { credit } = layout.given.authors;
	const at = credit && layout.lineAt(row, half);

	return at ? credit.isCurrent(at.file, at.line, at.side) : false;
}

export class InlineDiff implements DiffLayout {
	readonly split = false;
	readonly view: VirtualizedDiff;
	readonly model = $derived.by(() =>
		modelOf(this.given, this.shown(), buildInlineRows),
	);
	readonly topRow: number = $derived(topRowOf(this));
	readonly creditedRow = new CreditedRow();
	#list = $state.raw<DiffListHandle | null>(null);

	readonly #geometry = $derived.by(
		() =>
			new InlineRowGeometry(this.model, {
				numberColumns: this.numberColumns(),
				blameColumn: showsBlame(this.given),
			}),
	);
	readonly #blamed = $derived.by((): readonly BlameCell[] => {
		const { blame } = this.given.authors;
		return blame?.file
			? blame.cells(inlineShownLines(this.model.rows, blame.file.path))
			: [];
	});

	constructor(
		readonly given: DiffLayoutProps,
		private readonly shown: () => ShownRows,
		readonly numberColumns: () => 1 | 2,
	) {
		this.view = new VirtualizedDiff({
			...viewDeps(this, shown),
			geometry: () => this.#geometry,
		});
	}

	get list(): DiffListHandle | null {
		return this.#list;
	}

	mounted(list: DiffListHandle | null): void {
		this.#list = list;
	}

	lineAt(row: number): SideLine | undefined {
		const item = this.model.rows[row];
		if (item?.kind !== "line") return undefined;

		return inFile(this, item.path, {
			line: item.line,
			side: inlineSide(item.line),
		});
	}

	blameAt(row: number): BlameCell {
		return this.#blamed[row] ?? NO_CELL;
	}
}

export class SplitDiff implements DiffLayout {
	readonly split = true;
	readonly view: VirtualizedDiff;
	readonly model = $derived.by(() =>
		modelOf(this.given, this.shown(), buildSplitRows),
	);
	readonly topRow: number = $derived(topRowOf(this));
	readonly creditedRow = new CreditedRow();
	#list = $state.raw<DiffListHandle | null>(null);

	readonly #geometry = $derived.by(
		() => new SplitRowGeometry(this.model, showsBlame(this.given)),
	);
	readonly maxLeftPx: number = $derived.by(() => {
		const { metrics } = this.view.pane;
		return metrics ? this.#geometry.maxLeftPx(metrics) : 0;
	});
	readonly maxRightPx: number = $derived.by(() => {
		const { metrics } = this.view.pane;
		return metrics ? this.#geometry.maxRightPx(metrics) : 0;
	});
	readonly #blamed = $derived.by(() => {
		const { blame } = this.given.authors;
		if (!blame?.file) return null;

		const lines = splitShownLines(this.model.rows, blame.file.path);
		return {
			unchanged: blame.cells(lines.unchanged),
			old: blame.cells(lines.old),
			new: blame.cells(lines.new),
		};
	});

	constructor(
		readonly given: DiffLayoutProps,
		private readonly shown: () => ShownRows,
	) {
		this.view = new VirtualizedDiff({
			...viewDeps(this, shown),
			geometry: () => this.#geometry,
		});
	}

	get list(): DiffListHandle | null {
		return this.#list;
	}

	mounted(list: DiffListHandle | null): void {
		this.#list = list;
	}

	lineAt(row: number, half: LineSide): SideLine | undefined {
		const item = this.model.rows[row];
		if (item?.kind !== "pair") return undefined;

		const cell = half === "old" ? item.row.left : item.row.right;
		return inFile(this, item.path, cell && { line: cell.line, side: half });
	}

	blameAt(row: number): readonly BlameCell[] {
		const blamed = this.#blamed;
		const unchanged = this.lineAt(row, "new")?.line.origin === "Context";
		const columns = unchanged
			? [blamed?.unchanged]
			: [blamed?.old, blamed?.new];

		return columns.map((cells) => cells?.[row] ?? NO_CELL);
	}
}
