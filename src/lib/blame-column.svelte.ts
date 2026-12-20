import type { DiffRow } from "./diff-rows.js";
import { errorMessage } from "./error-report.js";
import {
	type Credits,
	IgnoreListRefused,
	type LastChange,
	type LineAuthors,
	type Refusal,
} from "./line-author.js";
import {
	type CreditedLine,
	creditedLine,
	type DiffSides,
	inlineSide,
	type LineSide,
	type ShownLines,
} from "./shown-file.js";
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
 *  one change last touched names it, and the rest of the run continues it. A
 *  row of a side no line of which can be credited says why, the first of its
 *  run starting it. */
export type BlameCell =
	| { readonly kind: "start"; readonly change: LastChange }
	| { readonly kind: "continued"; readonly change: LastChange }
	| {
			readonly kind: "refused";
			readonly reason: Refusal;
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
			const spans = spansOf(this.#sides(), file, this.#ignoreWhitespace());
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
			readonly reason: Refusal;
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

/** For each version of the file that `file` shows lines from, the lines it
 *  shows, lowest to highest. Both halves can show lines from one version, as
 *  a file shown whole shows the working tree's on either side, and that
 *  version is read once. */
function spansOf(
	sides: DiffSides,
	file: FileDiff,
	ignoreWhitespace: boolean,
): ShownLines[] {
	const lines = file.hunks.flatMap((hunk) => hunk.lines);
	const spans = new Map<string, ShownLines>();

	for (const side of ["old", "new"] as const) {
		for (const line of lines) {
			const credited = creditedLine(sides, file, line, side);
			if (credited === null) continue;

			const key = versionKey(credited.rev, credited.path);
			const span = spans.get(key) ?? spanAt(credited, ignoreWhitespace);
			spans.set(key, {
				...span,
				lines: {
					first: Math.min(span.lines.first, credited.line),
					last: Math.max(span.lines.last, credited.line),
				},
			});
		}
	}

	return [...spans.values()];
}

function spanAt(credited: CreditedLine, ignoreWhitespace: boolean): ShownLines {
	return {
		side: credited.rev,
		path: credited.path,
		lines: { first: credited.line, last: credited.line },
		shownId: credited.shownId,
		ignoreWhitespace,
	};
}

function versionKey(rev: ShownLines["side"], path: string): string {
	return JSON.stringify([rev, path]);
}
