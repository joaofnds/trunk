import type { DiffLine, FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { DiffSides } from "../files/diff-sides.js";
import { selectedLines } from "../files/shown-file.js";
import type { DiffHistory } from "../history/diff-history.js";
import { itemAt } from "../item-at.js";
import { resolveSide, sourceLineRange } from "../review/diff-anchor.js";
import { takesNewComment } from "./comment-offers.js";
import type { DiffCommenting } from "./diff-commenting.svelte.js";
import { isChange } from "./diff-line.js";
import type { SelectionActionsPlace } from "./hunk-layout.js";
import type { LineSelection } from "./line-selection.svelte.js";

interface SelectionActionsView {
	readonly selection: LineSelection;
	readonly comments: DiffCommenting;
	kind(): PanelDiffKind;
	sides(): DiffSides;
	ignoreWhitespace(): boolean;
	takesComments(): boolean;
	history(): DiffHistory | null;
}

export class DiffSelectionActions {
	readonly commentLineCount: number | null = $derived.by(() => {
		const { selection, comments } = this.view;
		const shown = selection.shown;
		if (!this.view.takesComments() || !shown || selection.lines.size === 0) {
			return null;
		}

		const lines = Array.from(selection.lines, (i) => itemAt(shown.lines, i));
		if (!comments.takesLines(shown.file, lines)) return null;

		const { start_line, end_line } = sourceLineRange(
			resolveSide(shown.file.status, lines),
			lines,
		);

		return end_line - start_line + 1;
	});

	readonly place: SelectionActionsPlace | null = $derived.by(() => {
		const { selection, comments } = this.view;
		const shown = selection.shown;
		if (comments.mode === "diff" || !shown || selection.lines.size === 0) {
			return null;
		}

		const places = Array.from(selection.lines);
		const lines = places.map((i) => itemAt(shown.lines, i));
		const history = this.linesHistory(shown.file, lines);
		if (this.commentLineCount === null && history === null) return null;

		return {
			hunkIndex: shown.hunkIndex,
			lineIndex: Math.max(...places),
			history,
			held: selection.held,
		};
	});

	constructor(private readonly view: SelectionActionsView) {}

	/** The range a held press is dragging is not final until the release. */
	get canComment(): boolean {
		return (
			this.place !== null &&
			this.commentLineCount !== null &&
			!this.view.selection.held
		);
	}

	selects(line: DiffLine): boolean {
		return (
			isChange(line) ||
			(this.view.takesComments() && takesNewComment(this.view.kind(), line)) ||
			(line.origin === "Context" && this.#showLines !== null)
		);
	}

	linesHistory(
		file: FileDiff,
		lines: readonly DiffLine[],
	): (() => void) | null {
		const showLines = this.#showLines;
		if (showLines === null) return null;

		const shown = selectedLines(this.view.sides(), file, lines, {
			ignoreWhitespace: this.view.ignoreWhitespace(),
		});

		return shown === null ? null : () => showLines(shown);
	}

	get #showLines(): DiffHistory["showLines"] {
		return this.view.history()?.showLines ?? null;
	}
}
