import {
	type BlameSpan,
	creditSource,
	type DiffSides,
	inlineSide,
	type Layers,
	type LineSide,
} from "./blame-target.js";
import type { DiffRow } from "./diff-rows.js";
import { errorMessage } from "./error-report.js";
import {
	IgnoreListRefused,
	type LastChange,
	type LineAuthors,
	UNSTAGED_CHANGE,
} from "./line-author.js";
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
 *  one change last touched names it, and the rest of the run continues it. */
export type BlameCell =
	| { readonly kind: "start"; readonly change: LastChange }
	| { readonly kind: "continued"; readonly change: LastChange }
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

/** The last change to each line of one version of the file, from the first
 *  line read on. */
interface VersionChanges {
	readonly first: number;
	readonly changes: readonly LastChange[];
}

/**
 * The blame column of one file of a diff: who last changed each line it shows,
 * grouped into runs of adjacent rows one change last touched.
 */
export class BlameColumn {
	readonly #authors: LineAuthors;
	readonly #sides: () => DiffSides;
	readonly #layers: (file: FileDiff) => Layers;
	#file = $state.raw<FileDiff | null>(null);
	#read = $state.raw<ReadonlyMap<string, VersionChanges> | null>(null);
	#status = $state.raw<BlameColumnStatus>({ kind: "closed" });
	#pointed = $state.raw<string | null>(null);
	/** The read whose answer the column shows when it comes, if any. */
	#reading: object | null = null;

	constructor(props: {
		authors: LineAuthors;
		sides: () => DiffSides;
		/** What the index and the working tree change in a file, which place
		 *  a line of the file shown whole in the index. */
		layers: (file: FileDiff) => Layers;
	}) {
		this.#authors = props.authors;
		this.#sides = props.sides;
		this.#layers = props.layers;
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
			const spans = spansOf(this.#sides(), file, this.#layers(file));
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
			const { change } = credit;
			return continues
				? { kind: "continued", change }
				: { kind: "start", change };
		});
	}

	async #readSpan(span: BlameSpan): Promise<[string, VersionChanges]> {
		const changes = await this.#authors.authorsOf(span);

		return [versionKey(span), { first: span.first, changes }];
	}

	#creditOf(row: ShownLine): Credit | null {
		const file = this.#file;
		const read = this.#read;
		if (file === null || read === null) return null;

		const source = creditSource(
			this.#sides(),
			file,
			row.line,
			row.side,
			this.#layers(file),
		);
		if (source === null) return null;
		if (source.kind === "unstaged")
			return { change: UNSTAGED_CHANGE, side: row.side };

		const version = read.get(versionKey(source));
		if (version === undefined) return null;

		const change = version.changes[source.line - version.first];
		return change === undefined ? null : { change, side: row.side };
	}
}

/** The last change to a row's line, and the side of the diff it reads from. */
interface Credit {
	readonly change: LastChange;
	readonly side: LineSide;
}

/** Whether `next` continues the run `previous` is in. A run ends where the rows
 *  move to the other side of the change, since a removed line and the line
 *  beside it come from different versions of the file. */
function sameRun(previous: Credit, next: Credit): boolean {
	return (
		changeKey(previous.change) === changeKey(next.change) &&
		previous.side === next.side
	);
}

/** The commit of a change, or the layer of one no commit holds yet. */
function changeKey(change: LastChange): string {
	if (change.commit !== null) return change.commit;

	return change.layer ?? "uncommitted";
}

/** For each version of the file git blames that `file` shows lines from, the
 *  lines it shows, lowest to highest. Both halves can show lines from one
 *  version, as the unstaged diff shows the index's on either side, and that
 *  version is read once. */
function spansOf(
	sides: DiffSides,
	file: FileDiff,
	layers: Layers,
): BlameSpan[] {
	const lines = file.hunks.flatMap((hunk) => hunk.lines);
	const spans = new Map<string, BlameSpan>();

	for (const side of ["old", "new"] as const) {
		for (const line of lines) {
			const source = creditSource(sides, file, line, side, layers);
			if (source === null || source.kind === "unstaged") continue;

			const key = versionKey(source);
			const span = spans.get(key) ?? {
				rev: source.rev,
				path: source.path,
				first: source.line,
				last: source.line,
			};
			spans.set(key, {
				...span,
				first: Math.min(span.first, source.line),
				last: Math.max(span.last, source.line),
			});
		}
	}

	return [...spans.values()];
}

function versionKey(version: Pick<BlameSpan, "rev" | "path">): string {
	return JSON.stringify([version.rev, version.path]);
}
