import {
	type BlameSpan,
	blameTarget,
	type DiffSides,
	inlineSide,
	type LineSide,
} from "./blame-target.js";
import type { DiffRow } from "./diff-rows.js";
import { errorMessage } from "./error-report.js";
import type { LineAuthor, LineAuthors } from "./line-author.js";
import type { DiffLine, FileDiff } from "./types.js";

/** A line as one row of a diff shows it, on the side that row reads it from. */
export interface ShownLine {
	readonly line: DiffLine;
	readonly side: LineSide;
}

/** The line of the file at `path` each row of the unified layout shows, read
 *  from the side its change leaves it on, or null where a row shows none. */
export function inlineShownLines(
	rows: readonly DiffRow[],
	path: string,
): (ShownLine | null)[] {
	return rows.map((row) =>
		row.kind === "line" && row.path === path
			? { line: row.line, side: inlineSide(row.line) }
			: null,
	);
}

/** What the blame column shows beside one row. The first row of a run of rows
 *  one commit last changed names its author, and the rest of the run continues
 *  it. */
export type BlameCell =
	| { readonly kind: "start"; readonly author: LineAuthor }
	| { readonly kind: "continued"; readonly author: LineAuthor }
	| { readonly kind: "none" };

/** Where the column stands: closed, reading who last changed the lines,
 *  showing them, or failed to read them with git's message. */
export type BlameColumnStatus =
	| { readonly kind: "closed" }
	| { readonly kind: "loading" }
	| { readonly kind: "ready" }
	| { readonly kind: "failed"; readonly message: string };

/** Who last changed each line of a side, from the span's first line on. */
interface SideAuthors {
	readonly first: number;
	readonly authors: readonly LineAuthor[];
}

const NOTHING_READ: SideAuthors = { first: 0, authors: [] };

/**
 * The blame column of one file of a diff: who last changed each line it shows,
 * grouped into runs of adjacent rows one commit last changed.
 */
export class BlameColumn {
	readonly #authors: LineAuthors;
	readonly #sides: () => DiffSides;
	#file = $state.raw<FileDiff | null>(null);
	#read = $state.raw<Record<LineSide, SideAuthors> | null>(null);
	#status = $state.raw<BlameColumnStatus>({ kind: "closed" });
	#pointed = $state.raw<string | null>(null);
	/** The read whose answer the column shows when it comes, if any. */
	#reading: object | null = null;

	constructor(props: { authors: LineAuthors; sides: () => DiffSides }) {
		this.#authors = props.authors;
		this.#sides = props.sides;
	}

	get status(): BlameColumnStatus {
		return this.#status;
	}

	/** The commit of the run the pointer rests on, whose runs the column marks. */
	get pointed(): string | null {
		return this.#pointed;
	}

	point(commit: string | null): void {
		this.#pointed = commit;
	}

	/** The file the column credits, or null while it is closed. */
	get file(): FileDiff | null {
		return this.#file;
	}

	/** Reads who last changed the lines `file` shows. */
	async open(file: FileDiff): Promise<void> {
		const reading = {};
		this.#reading = reading;
		this.#file = file;
		this.#read = null;
		this.#status = { kind: "loading" };

		try {
			const [old, after] = await Promise.all([
				this.#readSide(file, "old"),
				this.#readSide(file, "new"),
			]);
			if (this.#reading !== reading) return;

			this.#read = { old, new: after };
			this.#status = { kind: "ready" };
		} catch (e) {
			if (this.#reading !== reading) return;

			const message = errorMessage(e, "Could not read who changed these lines");
			this.#status = { kind: "failed", message };
		}
	}

	close(): void {
		this.#reading = null;
		this.#pointed = null;
		this.#file = null;
		this.#read = null;
		this.#status = { kind: "closed" };
	}

	/** The cell beside each of `rows`, shown in that order from the column's
	 *  file, where a null row holds no line of it. */
	cells(rows: readonly (ShownLine | null)[]): BlameCell[] {
		let previous: Credit | null = null;

		return rows.map((row) => {
			const credit = row === null ? null : this.#creditOf(row);
			const continues =
				credit !== null && previous !== null && sameRun(previous, credit);
			previous = credit;

			if (credit === null) return { kind: "none" };
			const { author } = credit;
			return continues
				? { kind: "continued", author }
				: { kind: "start", author };
		});
	}

	async #readSide(file: FileDiff, side: LineSide): Promise<SideAuthors> {
		const span = spanOn(this.#sides(), file, side);
		if (span === null) return NOTHING_READ;

		const authors = await this.#authors.authorsOf(span);

		return { first: span.first, authors };
	}

	#creditOf(row: ShownLine): Credit | null {
		const file = this.#file;
		const read = this.#read;
		if (file === null || read === null) return null;

		const target = blameTarget(this.#sides(), file, row.line, row.side);
		if (target === null) return null;

		const side = read[row.side];
		const author = side.authors[target.line - side.first];
		return author === undefined ? null : { author, side: row.side };
	}
}

/** Who last changed a row's line, and the side of the change it reads from. */
interface Credit {
	readonly author: LineAuthor;
	readonly side: LineSide;
}

/** Whether `next` continues the run `previous` is in. A run ends where the rows
 *  move to the other side of the change, since a removed line and the line
 *  beside it come from different versions of the file. */
function sameRun(previous: Credit, next: Credit): boolean {
	return (
		previous.author.commit === next.author.commit && previous.side === next.side
	);
}

/** The lines `file` shows on `side`, first to last, as that side's commit
 *  holds them, or null where it shows none there. A diff lists each side's
 *  lines in ascending order. */
function spanOn(
	sides: DiffSides,
	file: FileDiff,
	side: LineSide,
): BlameSpan | null {
	const targets = file.hunks
		.flatMap((hunk) => hunk.lines)
		.map((line) => blameTarget(sides, file, line, side))
		.filter((target) => target !== null);
	const first = targets.at(0);
	const last = targets.at(-1);
	if (first === undefined || last === undefined) return null;

	return {
		commit: first.commit,
		path: first.path,
		first: first.line,
		last: last.line,
	};
}
