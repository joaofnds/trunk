import type { DiffLine, FileDiff } from "../command-replies.js";
import { selectedLines } from "../files/shown-file.js";
import type { PressTarget } from "../history/history-press.svelte.js";
import type { PanelDiffKind } from "../review/comment-matching.js";
import type { DiffCommenting } from "../review/diff-commenting.svelte.js";
import { resolveSide, sourceLineRange } from "./diff-anchor.js";
import { isChange, takesNewComment } from "./diff-line.js";
import type { DiffSides } from "./diff-sides.js";
import type { SelectionActionsPlace } from "./hunk-layout.js";
import type { LineSelection } from "./line-selection.svelte.js";

interface SelectionActionsView {
	readonly selection: LineSelection;
	readonly comments: DiffCommenting;
	kind(): PanelDiffKind;
	sides(): DiffSides;
	ignoreWhitespace(): boolean;
	/** Whether a line of this diff can take a new comment, as the hunk's
	 *  Comment action can. */
	takesComments(): boolean;
	/** Presses for the history of lines, or undefined where the diff offers
	 *  none. */
	onlinehistory(): ((target: PressTarget) => void) | undefined;
}

/** What a diff offers to do with the lines selected in it: comment on them,
 *  and list the commits that changed them. Construct during component
 *  initialisation. */
export class DiffSelectionActions {
	/** Where the selection's actions sit: its last line, from the press that
	 *  starts the range, while no comment on lines is open. Null where there is
	 *  nothing to offer. */
	readonly place: SelectionActionsPlace | null = $derived.by(() => {
		const { selection, comments } = this.view;
		const { shown } = selection;
		if (comments.mode === "diff" || !shown || selection.lines.size === 0)
			return null;

		const places = [...selection.lines];
		const lines = places.map((i) => shown.lines[i]);
		const commentCount = this.#commentCount(shown.file, lines);
		const history = this.linesHistory(shown.file, lines);
		if (commentCount === null && history === null) return null;

		return {
			path: shown.path,
			hunkIndex: shown.hunkIndex,
			lineIndex: Math.max(...places),
			commentCount,
			history,
			held: selection.held,
		};
	});

	constructor(private readonly view: SelectionActionsView) {}

	/** Whether the selection can be commented on now. The range a held press is
	 *  dragging is not final until the release. */
	get canComment(): boolean {
		return this.place?.commentCount != null && !this.view.selection.held;
	}

	/** A changed line selects for staging, and an unchanged one only where a
	 *  comment can be left on it or its history listed, since staging has
	 *  nothing to do with it. */
	selects(line: DiffLine): boolean {
		return (
			isChange(line) ||
			(this.view.takesComments() && takesNewComment(this.view.kind(), line)) ||
			(line.origin === "Context" && this.view.onlinehistory() !== undefined)
		);
	}

	/** What presses for the history of these lines, on the side of the diff they
	 *  are shown on, or null where they are no lines of a file. */
	readonly linesHistory = (
		file: FileDiff,
		lines: readonly DiffLine[],
	): (() => void) | null => {
		const list = this.view.onlinehistory();
		if (list === undefined) return null;

		const shown = selectedLines(
			this.view.sides(),
			file,
			lines,
			this.view.ignoreWhitespace(),
		);
		return shown === null ? null : () => list({ kind: "lines", shown });
	};

	/** How many lines a comment on `lines` covers, or null where one cannot take
	 *  them. */
	#commentCount(file: FileDiff, lines: readonly DiffLine[]): number | null {
		if (!this.view.takesComments()) return null;
		if (!this.view.comments.takesLines(file, lines)) return null;

		const { start_line, end_line } = sourceLineRange(
			resolveSide(file.status, lines),
			lines,
		);
		return end_line - start_line + 1;
	}
}
