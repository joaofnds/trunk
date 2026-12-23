import type { DiffLine, FileDiff, OriginRefusal } from "../command-replies.js";
import type { DiffRow } from "../diff/diff-rows.js";
import type { DiffSides } from "../diff/diff-sides.js";
import { errorMessage } from "../error-report.js";
import {
	creditedLine,
	inlineSide,
	type LineSide,
	type ShownLines,
	shownSpans,
	versionKey,
} from "../files/shown-file.js";
import { authorColors } from "./author-colors.js";
import {
	type Credits,
	IgnoreListRefused,
	type LastChange,
	type LineAuthors,
} from "./line-author.js";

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

/** The lines of a file each row of the split layout shows, as the column between
 *  the halves credits them: an unchanged line once, since both halves show the
 *  same text, and a changed row's halves each on its own side. */
export interface SplitShownLines {
	readonly unchanged: (ShownLine | null)[];
	readonly old: (ShownLine | null)[];
	readonly new: (ShownLine | null)[];
}

/** The lines of the file at `path` each row of the split layout shows. */
export function splitShownLines(
	rows: readonly DiffRow[],
	path: string,
): SplitShownLines {
	const shown: SplitShownLines = { unchanged: [], old: [], new: [] };
	for (const row of rows) {
		const pair = row.kind === "pair" && row.path === path ? row.row : null;
		const before = pair?.left?.line;
		const after = pair?.right?.line;
		const unchanged = after?.origin === "Context";

		shown.unchanged.push(unchanged ? { line: after, side: "new" } : null);
		shown.old.push(before && !unchanged ? { line: before, side: "old" } : null);
		shown.new.push(after && !unchanged ? { line: after, side: "new" } : null);
	}

	return shown;
}

/** What the blame column shows beside one row. The first row of a run of rows
 *  one change last touched names it, and the rest of the run continues it. A
 *  row of a side no line of which can be credited says why, the first of its
 *  run starting it. */
export type BlameCell =
	| { readonly kind: "start"; readonly change: LastChange }
	| { readonly kind: "continued"; readonly change: LastChange }
	| {
			readonly kind: "refused";
			readonly reason: OriginRefusal;
			readonly starts: boolean;
	  }
	| { readonly kind: "none" };

/** Why the column could not read who changed the lines: git's message, and
 *  whether git refused an ignore list. */
export interface BlameFailure {
	readonly message: string;
	readonly listRefused: boolean;
}

/** Where the column stands: closed, reading who last changed the lines,
 *  showing them, or failed to read them. */
export type BlameColumnStatus =
	| { readonly kind: "closed" }
	| { readonly kind: "loading" }
	| { readonly kind: "ready" }
	| ({ readonly kind: "failed" } & BlameFailure);

/** What reading the lines of one version of the file found, from the first
 *  line read on. */
interface VersionCredits {
	readonly first: number;
	readonly credits: Credits;
}

/**
 * The blame column of one file of a diff: who last changed each line it shows,
 * grouped into runs of adjacent rows one change last touched.
 */
export class BlameColumn {
	readonly #authors: LineAuthors;
	readonly #sides: () => DiffSides;
	readonly #ignoreWhitespace: () => boolean;
	#file = $state.raw<FileDiff | null>(null);
	#read = $state.raw<ReadonlyMap<string, VersionCredits> | null>(null);
	#status = $state.raw<BlameColumnStatus>({ kind: "closed" });
	#pointed = $state.raw<string | null>(null);
	readonly #colors = $derived(
		authorColors(
			[...(this.#read?.values() ?? [])].flatMap(({ credits }) =>
				credits.status === "credited" ? authorsOf(credits.changes) : [],
			),
		),
	);
	/** The read whose answer the column shows when it comes, if any. */
	#reading: object | null = null;

	constructor(props: {
		authors: LineAuthors;
		sides: () => DiffSides;
		/** Whether the diff ignores whitespace, which decides the lines an
		 *  uncommitted change wrote. */
		ignoreWhitespace: () => boolean;
	}) {
		this.#authors = props.authors;
		this.#sides = props.sides;
		this.#ignoreWhitespace = props.ignoreWhitespace;
	}

	get status(): BlameColumnStatus {
		return this.#status;
	}

	/** The author of the run the pointer rests on, whose runs the column marks. */
	get pointed(): string | null {
		return this.#pointed;
	}

	point(author: string | null): void {
		this.#pointed = author;
	}

	/** The color that tells `author` from the file's other authors, as the number
	 *  of its token. */
	colorOf(author: string): number | undefined {
		return this.#colors.get(author);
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
			const spans = shownSpans(this.#sides(), file, this.#ignoreWhitespace());
			const read = await Promise.all(spans.map((span) => this.#readSpan(span)));
			if (this.#reading !== reading) return;

			this.#read = new Map(read);
			this.#status = { kind: "ready" };
		} catch (e) {
			if (this.#reading !== reading) return;

			const message = errorMessage(e, "Could not read who changed these lines");
			this.#status = {
				kind: "failed",
				message,
				listRefused: e instanceof IgnoreListRefused,
			};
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
			if (credit.kind === "refused")
				return { kind: "refused", reason: credit.reason, starts: !continues };

			const { change } = credit;
			return continues
				? { kind: "continued", change }
				: { kind: "start", change };
		});
	}

	async #readSpan(shown: ShownLines): Promise<[string, VersionCredits]> {
		const credits = await this.#authors.creditsOf(shown);
		const first = shown.lines.first;

		return [versionKey(shown.side, shown.path), { first, credits }];
	}

	#creditOf(row: ShownLine): Credit | null {
		const file = this.#file;
		const read = this.#read;
		if (file === null || read === null) return null;

		const credited = creditedLine(this.#sides(), file, row.line, row.side);
		if (credited === null) return null;

		const version = read.get(versionKey(credited.rev, credited.path));
		if (version === undefined) return null;

		const { credits } = version;
		const side = row.side;
		if (credits.status === "refused")
			return { kind: "refused", reason: credits.reason, side };

		const change = credits.changes[credited.line - version.first];
		return change === undefined ? null : { kind: "change", change, side };
	}
}

function authorsOf(changes: readonly LastChange[]): string[] {
	return changes.flatMap((change) =>
		change.commit === null ? [] : [change.name],
	);
}

/** What the column names a row's line by, and the side of the diff it reads
 *  from: its last change, or why no line of its side can be credited. */
type Credit =
	| {
			readonly kind: "change";
			readonly change: LastChange;
			readonly side: LineSide;
	  }
	| {
			readonly kind: "refused";
			readonly reason: OriginRefusal;
			readonly side: LineSide;
	  };

/** Whether `next` continues the run `previous` is in. A run ends where the rows
 *  move to the other side of the change, since a removed line and the line
 *  beside it come from different versions of the file. */
function sameRun(previous: Credit, next: Credit): boolean {
	return creditKey(previous) === creditKey(next) && previous.side === next.side;
}

/** The commit of a change, the uncommitted change itself, or the refusal. */
function creditKey(credit: Credit): string {
	if (credit.kind === "refused") return `refused:${credit.reason}`;

	const { change } = credit;
	return change.commit ?? change.change;
}
