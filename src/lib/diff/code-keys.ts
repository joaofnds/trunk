import type { Attachment } from "svelte/attachments";
import type { DiffLine, FileDiff } from "../command-replies.js";
import type { LineSide } from "../files/shown-file.js";
import type { LineAuthor } from "../history/line-author.js";
import type { LineCredit } from "../history/line-credit.svelte.js";
import { keyChord } from "../keyboard.js";

interface LineKeys {
	step(by: 1 | -1): void;
	open(): void;
	toSide?(side: LineSide): void;
}

/** A control inside the code, such as a line-number grip, keeps its own
 *  keys. The code is marked `data-keyed` only from a key to the next pointer
 *  press, so a click shows no mark. The role arrives with the stop, since a
 *  stop with no role tells a screen reader nothing. */
export function codeKeys(keys: LineKeys): Attachment<HTMLElement> {
	return (code) => {
		code.tabIndex = 0;
		code.setAttribute("role", "textbox");
		code.setAttribute("aria-readonly", "true");
		code.setAttribute("aria-multiline", "true");
		code.setAttribute("aria-label", "Code");

		function handle(event: KeyboardEvent) {
			if (event.target !== code || !take(keyChord(event), keys)) return;

			event.preventDefault();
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
			]) {
				code.removeAttribute(name);
			}
		};
	};
}

function take(chord: string, keys: LineKeys): boolean {
	if (chord === "ArrowDown") keys.step(1);
	else if (chord === "ArrowUp") keys.step(-1);
	else if (chord === "Enter") keys.open();
	else if (chord === "ArrowLeft" && keys.toSide) keys.toSide("old");
	else if (chord === "ArrowRight" && keys.toSide) keys.toSide("new");
	else return false;

	return true;
}

export function forgetKeys(code: Element): void {
	code.removeAttribute("data-keyed");
}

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

export interface SideLine {
	readonly file: FileDiff;
	readonly line: DiffLine;
	readonly side: LineSide;
}

interface CreditKeyProps {
	readonly credit: LineCredit;
	readonly rowCount: () => number;
	readonly lineAt: (row: number, half: LineSide) => SideLine | undefined;
	readonly topRow: () => number;
	readonly reveal: (row: number) => void;
	readonly onopen: (author: LineAuthor) => void;
}

export function inlineCreditKeys(props: CreditKeyProps): LineKeys {
	const { step, open } = splitCreditKeys(props);
	return { step, open };
}

export function splitCreditKeys(props: CreditKeyProps): Required<LineKeys> {
	const { credit, lineAt } = props;

	function current(): { row: number; side: LineSide } | null {
		const count = props.rowCount();
		for (let row = 0; row < count; row++) {
			for (const side of ["old", "new"] as const) {
				const at = lineAt(row, side);
				if (at && credit.isCurrent(at.file, at.line, at.side)) {
					return { row, side: at.side };
				}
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
