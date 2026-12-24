import type { Attachment } from "svelte/attachments";
import type { DiffLine, FileDiff } from "../command-replies.js";
import type { LineSide } from "../files/shown-file.js";
import type { LineAuthor } from "../history/line-author.js";
import type { LineCredit } from "../history/line-credit.svelte.js";
import { keyChord } from "../keyboard.js";

export interface LineKeys {
	/** Moves the reader's line to the next line below (1) or above (-1). */
	step(by: 1 | -1): void;
	/** Acts on the reader's line. */
	open(): void;
	/** Moves the reader's line to one half of a split row. Without it, Left and
	 *  Right scroll the code as they always did. */
	toSide?(side: LineSide): void;
}

/** Makes the code one stop in the Tab order, read as read-only text, whose
 *  arrow keys move the reader's line. A control inside the code, such as a
 *  line-number grip, keeps its own keys. The code is marked `data-keyed` from a
 *  key it takes until the next pointer press, so its line can show where the
 *  keys are without marking a click. The role arrives with the stop, since a
 *  stop on an element with no role a reader can operate tells them nothing. */
export function codeKeys(keys: LineKeys): Attachment<HTMLElement> {
	return (code) => {
		code.tabIndex = 0;
		code.setAttribute("role", "textbox");
		code.setAttribute("aria-readonly", "true");
		code.setAttribute("aria-multiline", "true");
		code.setAttribute("aria-label", "Code");

		function handle(e: KeyboardEvent) {
			if (e.target !== code || !take(keyChord(e), keys)) return;

			e.preventDefault();
			code.toggleAttribute("data-keyed", true);
		}

		const forget = () => forgetKeys(code);

		code.addEventListener("keydown", handle);
		code.addEventListener("pointerdown", forget);
		return () => {
			code.removeEventListener("keydown", handle);
			code.removeEventListener("pointerdown", forget);
			forget();
			for (const name of [
				"tabindex",
				"role",
				"aria-readonly",
				"aria-multiline",
				"aria-label",
			])
				code.removeAttribute(name);
		};
	};
}

/** Acts on `chord`, or returns false where the code has no use for it. */
function take(chord: string, keys: LineKeys): boolean {
	if (chord === "ArrowDown") keys.step(1);
	else if (chord === "ArrowUp") keys.step(-1);
	else if (chord === "Enter") keys.open();
	else if (chord === "ArrowLeft" && keys.toSide) keys.toSide("old");
	else if (chord === "ArrowRight" && keys.toSide) keys.toSide("new");
	else return false;

	return true;
}

/** Takes the mark of the keys off the code, for a pointer that has moved its
 *  line since. */
export function forgetKeys(code: Element): void {
	code.removeAttribute("data-keyed");
}

/** The first row from `start`, going down (1) or up (-1), that holds a line. */
export function lineRowFrom(
	start: number,
	by: 1 | -1,
	count: number,
	holdsLine: (row: number) => boolean,
): number | null {
	for (let row = start; row >= 0 && row < count; row += by) {
		if (holdsLine(row)) return row;
	}
	return null;
}

/** A line a row of the code shows on one side, and the file it belongs to. */
export interface SideLine {
	readonly file: FileDiff;
	readonly line: DiffLine;
	readonly side: LineSide;
}

interface CreditKeyProps {
	credit: LineCredit;
	rowCount: () => number;
	/** The line a row shows on one half, or its one line whichever half is
	 *  asked for where a view shows each line once. */
	lineAt: (row: number, half: LineSide) => SideLine | undefined;
	/** The row at the top of the code in view. */
	topRow: () => number;
	reveal: (row: number) => void;
	onopen: (author: LineAuthor) => void;
}

/** The keys that move `credit` through a view showing each line once, as the
 *  unified and full-file views do. */
export function inlineCreditKeys(props: CreditKeyProps): LineKeys {
	const { step, open } = splitCreditKeys(props);
	return { step, open };
}

/** The keys that move `credit` through a split view. Up and Down keep to the
 *  half the reader's line is in, passing rows that hold nothing there, and
 *  Left and Right cross to the other half of its row. With no line yet, a key
 *  starts on the first line in view, in the new half unless it names a half. */
export function splitCreditKeys(props: CreditKeyProps): Required<LineKeys> {
	const { credit, lineAt } = props;

	function current(): { row: number; side: LineSide } | null {
		const count = props.rowCount();
		for (let row = 0; row < count; row++) {
			for (const side of ["old", "new"] as const) {
				const at = lineAt(row, side);
				if (at && credit.isCurrent(at.file, at.line, at.side))
					return { row, side: at.side };
			}
		}
		return null;
	}

	function lineRowOn(side: LineSide, start: number, by: 1 | -1) {
		return lineRowFrom(
			start,
			by,
			props.rowCount(),
			(row) => lineAt(row, side) !== undefined,
		);
	}

	function moveTo(row: number | null, side: LineSide) {
		const at = row === null ? undefined : lineAt(row, side);
		if (row === null || at === undefined) return;

		void credit.choose(at.file, at.line, at.side);
		props.reveal(row);
	}

	return {
		step(by) {
			const at = current();
			if (at === null) moveTo(lineRowOn("new", props.topRow(), 1), "new");
			else moveTo(lineRowOn(at.side, at.row + by, by), at.side);
		},
		toSide(side) {
			const at = current();
			moveTo(at === null ? lineRowOn(side, props.topRow(), 1) : at.row, side);
		},
		open() {
			credit.open(props.onopen);
		},
	};
}
