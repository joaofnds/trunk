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
import { attachRanges } from "./diff-ranges.js";
import type { ReadingAnchor } from "./diff-reading-place.svelte.js";
import { InlineRowGeometry, SplitRowGeometry } from "./diff-row-geometry.js";
import type { DiffRowModel } from "./diff-rows.js";
import { inlineShownLines, splitShownLines } from "./shown-lines.js";
import { VirtualizedDiff } from "./virtualized-diff.svelte.js";

/** What every layout of a diff's source is given. */
export interface DiffLayoutProps {
	fileDiffs: FileDiff[];
	diffKind: PanelDiffKind;
	repoPath: string;
	activeMatch: DiffMatch | null;
	showInvisibles: boolean;
	wordWrap: boolean;
	takesComments: boolean;
	reviewFilter: ReviewFilter;
	viewComments: Thread[];
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	/** The open comment composer, drawn under the line its comment ends on. */
	composer: DiffComposer | null;
	/** Where the viewport opens after a subject or mode change. */
	startAt: ReadingAnchor | null;
	/** Which threads are folded, shared with the views the diff switches to. */
	folds: ThreadFolds;
	/** Who last changed the line the reader clicks, or null where the diff
	 *  credits no line. */
	credit: LineCredit | null;
	onopencredit: (author: LineAuthor) => void;
	onopenbefore?: (author: LineAuthor) => void;
	/** Who last changed each line of one file, or null where the diff offers no
	 *  column. */
	blame: BlameColumn | null;
}

/** Which of the files' lines a layout shows, and which headers. */
export interface ShownRows {
	readonly content: ContentMode;
	readonly collapsed: Set<string>;
	readonly fileHeaders: boolean;
}

/** The rows a layout made of a diff, for the surface that draws them. */
export interface DiffLayout {
	readonly given: DiffLayoutProps;
	/** Whether each side of the change has a column of its own. */
	readonly split: boolean;
	readonly model: DiffRowModel;
	readonly view: VirtualizedDiff;
	/** The mounted row the reader's credit is drawn over. */
	readonly creditedRow: CreditedRow;
	/** The mounted list, which the surface binds. */
	list: DiffListHandle | null;
	/** The first row the reader sees whole, which names its run's author even
	 *  where the run started above it. */
	readonly topRow: number;
	/** The line a row shows on one half. A layout with one column shows its line
	 *  whichever half is asked for. */
	lineAt(row: number, half: LineSide): SideLine | undefined;
}

const NO_CELL: BlameCell = { kind: "none" };

function modelOf(
	{
		fileDiffs,
		viewComments,
		reviewFilter,
		showInvisibles,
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
			invisibles: showInvisibles,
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
		wordWrap: () => given.wordWrap,
		composer: () => given.composer?.place ?? null,
		list: () => layout.list,
		startAt: () => given.startAt,
		content: () => shown().content,
	};
}

function showsBlame({ blame }: DiffLayoutProps): boolean {
	return blame?.file != null;
}

function topRowOf({ given, list }: DiffLayout): number {
	return given.blame?.file ? (list?.firstWholeIndex() ?? 0) : 0;
}

function inFile(
	{ given }: DiffLayout,
	path: string,
	shown: ShownLine | null,
): SideLine | undefined {
	const file = given.fileDiffs.find((diff) => diff.path === path);
	return shown && file ? { file, ...shown } : undefined;
}

/** Whether the line a row shows on one half is the one the reader's credit is
 *  on. */
export function isCredited(
	layout: DiffLayout,
	row: number,
	half: LineSide,
): boolean {
	const { credit } = layout.given;
	const at = credit && layout.lineAt(row, half);

	return at ? credit.isCurrent(at.file, at.line, at.side) : false;
}

/** A diff with each line on a row of its own. Construct during component
 *  initialisation. */
export class InlineDiff implements DiffLayout {
	readonly split = false;
	readonly view: VirtualizedDiff;
	readonly model = $derived.by(() =>
		modelOf(this.given, this.shown(), buildInlineRows),
	);
	readonly topRow: number = $derived(topRowOf(this));
	readonly creditedRow = new CreditedRow();
	list = $state.raw<DiffListHandle | null>(null);

	readonly #geometry = $derived.by(
		() =>
			new InlineRowGeometry(this.model, {
				numberColumns: this.numberColumns(),
				blameColumn: showsBlame(this.given),
			}),
	);
	readonly #blamed = $derived.by((): BlameCell[] => {
		const { blame } = this.given;
		return blame?.file
			? blame.cells(inlineShownLines(this.model.rows, blame.file.path))
			: [];
	});

	/** `numberColumns` is two for a change, the old number and the new, and one
	 *  for a file shown whole, whose numbers agree. */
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

	lineAt(row: number): SideLine | undefined {
		const item = this.model.rows[row];
		if (item?.kind !== "line") return undefined;

		return inFile(this, item.path, {
			line: item.line,
			side: inlineSide(item.line),
		});
	}

	/** What the blame column shows beside a row. */
	blameAt(row: number): BlameCell {
		return this.#blamed[row] ?? NO_CELL;
	}
}

/** A diff with the old text on the left of each row and the new text on the
 *  right. Construct during component initialisation. */
export class SplitDiff implements DiffLayout {
	readonly split = true;
	readonly view: VirtualizedDiff;
	readonly model = $derived.by(() =>
		modelOf(this.given, this.shown(), buildSplitRows),
	);
	readonly topRow: number = $derived(topRowOf(this));
	readonly creditedRow = new CreditedRow();
	list = $state.raw<DiffListHandle | null>(null);

	readonly #geometry = $derived.by(
		() => new SplitRowGeometry(this.model, showsBlame(this.given)),
	);
	/** How far each half pans, so its widest line shows to its end. */
	readonly maxLeftPx: number = $derived.by(() => {
		const { metrics } = this.view.pane;
		return metrics ? this.#geometry.maxLeftPx(metrics) : 0;
	});
	readonly maxRightPx: number = $derived.by(() => {
		const { metrics } = this.view.pane;
		return metrics ? this.#geometry.maxRightPx(metrics) : 0;
	});
	readonly #blamed = $derived.by(() => {
		const { blame } = this.given;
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

	lineAt(row: number, half: LineSide): SideLine | undefined {
		const item = this.model.rows[row];
		if (item?.kind !== "pair") return undefined;

		const cell = half === "old" ? item.row.left : item.row.right;
		return inFile(this, item.path, cell && { line: cell.line, side: half });
	}

	/** What the blame column shows between the halves of a row: one cell where
	 *  both halves show the same text, and otherwise the old text's before the
	 *  new text's. */
	blameAt(row: number): BlameCell[] {
		const blamed = this.#blamed;
		const unchanged = this.lineAt(row, "new")?.line.origin === "Context";
		const columns = unchanged
			? [blamed?.unchanged]
			: [blamed?.old, blamed?.new];

		return columns.map((cells) => cells?.[row] ?? NO_CELL);
	}
}
