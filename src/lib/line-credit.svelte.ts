import { SvelteMap } from "svelte/reactivity";
import type { DiffLine, FileDiff, OriginRefusal } from "./command-replies.js";
import type { DiffSides } from "./diff-sides.js";
import { errorMessage } from "./error-report.js";
import {
	IgnoreListRefused,
	type LastChange,
	type LineAuthor,
	type LineAuthors,
	refusalDetail,
	uncommittedLabel,
} from "./line-author.js";
import { exactLabel } from "./relative-time.js";
import {
	type CreditedLine,
	creditedLine,
	type LineSide,
	type ShownLines,
	shownSpans,
	versionKey,
} from "./shown-file.js";

/** What reading a line's author found: its last change, or why no line of its
 *  file can be credited. A read fails with git's message, and says whether git
 *  refused an ignore list, which a blame without the lists gets past. */
type Found =
	| { readonly status: "ready"; readonly change: LastChange }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "failed";
			readonly message: string;
			readonly listRefused: boolean;
	  };

/** What reading lines of one version of a file found: who last changed each
 *  line from `first` to `last`, why no line of it can be credited, or why the
 *  read of those lines failed. */
type VersionRead =
	| {
			readonly status: "credited";
			readonly first: number;
			readonly last: number;
			readonly changes: readonly LastChange[];
	  }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "failed";
			readonly first: number;
			readonly last: number;
			readonly message: string;
			readonly listRefused: boolean;
	  };

/** What the credit of the reader's line holds now. */
export type CreditAnswer =
	| { readonly status: "none" }
	| { readonly status: "loading" }
	| Found;

const NONE: CreditAnswer = { status: "none" };
const LOADING: CreditAnswer = { status: "loading" };

interface Chosen {
	readonly file: FileDiff;
	readonly line: DiffLine;
	readonly side: LineSide;
	readonly credited: CreditedLine;
	/** The line's number in the version its side shows. */
	readonly number: number;
	readonly key: string;
	/** Which version of which file holds the line, with the whitespace setting
	 *  it is read under. */
	readonly version: string;
	/** Whether a screen reader hears its credit, which a line the pointer only
	 *  moves onto keeps quiet. */
	readonly heard: boolean;
}

/**
 * The line the reader is on in a diff, and who last changed it. The first line
 * chosen in a version of a file reads every line the diff shows of that version
 * in one blame, so moving to another line answers at once, as an editor that
 * blames the whole file does. A file read ahead answers its first line at once
 * too. One read runs at a time, and a line chosen while it runs waits for it, so
 * moving quickly into a version nobody read yet reads it once. With the credit
 * turned off nothing is read and no line is marked.
 */
export class LineCredit {
	readonly #authors: LineAuthors;
	readonly #enabled: () => boolean;
	readonly #sides: () => DiffSides;
	readonly #ignoreWhitespace: () => boolean;
	readonly #capacity: number;
	readonly #leaveListsOut: () => void;
	#chosen = $state.raw<Chosen | null>(null);
	/** What each version's read found, the least recent first. */
	readonly #reads = new SvelteMap<string, VersionRead>();
	#wanted: Chosen | null = null;
	/** The versions to read before the reader is on a line of them, the first to
	 *  read first. */
	#ahead: readonly ShownLines[] = [];
	#reading: Promise<void> | null = null;
	/** How often it forgot what it read, so a read begun before it forgot keeps
	 *  nothing it found. */
	#forgotten = 0;

	constructor(props: {
		authors: LineAuthors;
		enabled: () => boolean;
		sides: () => DiffSides;
		/** Whether the diff ignores whitespace, which decides the lines an
		 *  uncommitted change wrote. */
		ignoreWhitespace: () => boolean;
		/** How many versions' reads are kept for a reader returning to one. */
		capacity: number;
		/** Blames without the ignore lists, as a retry does where git refused
		 *  one. */
		leaveListsOut: () => void;
	}) {
		this.#authors = props.authors;
		this.#enabled = props.enabled;
		this.#sides = props.sides;
		this.#ignoreWhitespace = props.ignoreWhitespace;
		this.#capacity = props.capacity;
		this.#leaveListsOut = props.leaveListsOut;
	}

	get answer(): CreditAnswer {
		const chosen = this.#current();
		if (chosen === null) return NONE;

		return this.#answerFor(chosen);
	}

	/** The file of the reader's line, and the line's side and number in the
	 *  version that side shows. */
	get chosenLine(): {
		file: FileDiff;
		side: LineSide;
		number: number;
	} | null {
		const chosen = this.#current();
		if (chosen === null) return null;

		return { file: chosen.file, side: chosen.side, number: chosen.number };
	}

	/** Whether `line`, shown on `side` of `file`, is the reader's line. */
	isCurrent(file: FileDiff, line: DiffLine, side: LineSide): boolean {
		const chosen = this.#current();
		if (chosen === null) return false;

		const credited = creditedLine(this.#sides(), file, line, side);
		return credited !== null && this.#keyOf(credited, side) === chosen.key;
	}

	/** Makes `line`, shown on `side` of `file`, the reader's line, and settles
	 *  once its author and any line chosen after it are read. */
	choose(file: FileDiff, line: DiffLine, side: LineSide): Promise<void> {
		return this.#choose(file, line, side, true);
	}

	/** Makes the line the pointer is on the reader's line, as `choose` does,
	 *  without telling a screen reader, since that line follows the pointer
	 *  rather than a choice. */
	point(file: FileDiff, line: DiffLine, side: LineSide): Promise<void> {
		return this.#choose(file, line, side, false);
	}

	/** Reads who last changed every line the diff shows of `file` before the
	 *  reader is on one, the version after the change first, in place of any other
	 *  file still to read ahead. A line the reader chooses meanwhile is read before
	 *  the rest. */
	readAhead(file: FileDiff): Promise<void> {
		if (!this.#enabled()) return Promise.resolve();

		this.#ahead = shownSpans(
			this.#sides(),
			file,
			this.#ignoreWhitespace(),
		).reverse();
		return this.#keepReading();
	}

	#choose(
		file: FileDiff,
		line: DiffLine,
		side: LineSide,
		heard: boolean,
	): Promise<void> {
		if (!this.#enabled()) return Promise.resolve();

		const credited = creditedLine(this.#sides(), file, line, side);
		if (credited === null) {
			this.#chosen = null;
			return Promise.resolve();
		}

		const chosen = {
			file,
			line,
			side,
			credited,
			number: credited.line,
			key: this.#keyOf(credited, side),
			version: readKey({
				side: credited.rev,
				path: credited.path,
				shownId: credited.shownId,
				ignoreWhitespace: this.#ignoreWhitespace(),
			}),
			heard,
		};
		this.#chosen = chosen;
		const found = this.#answerFor(chosen).status;
		if (found === "ready" || found === "refused") return Promise.resolve();

		return this.#read(chosen);
	}

	/** What a screen reader hears once the reader's line is read. */
	get news(): string {
		const line = this.chosenLine;
		const answer = this.answer;
		if (line === null || !this.#chosen?.heard) return "";

		const where = `${line.side === "old" ? "Before" : "After"}, line ${line.number}`;
		switch (answer.status) {
			case "ready":
				return `${where}, ${lastChanged(answer.change)}`;
			case "refused":
				return `${where}. ${refusalDetail(answer.reason)}`;
			case "failed":
				return `${where}, could not read who last changed it: ${answer.message}`;
			default:
				return "";
		}
	}

	/** Reads the reader's line again, as after a read that failed, or leaves
	 *  the ignore lists out where git refused one. */
	retry(): Promise<void> {
		const chosen = this.#current();
		if (chosen === null) return Promise.resolve();

		const found = this.answer;
		if (found.status === "failed" && found.listRefused) {
			this.#leaveListsOut();
			return Promise.resolve();
		}

		return this.#read(chosen);
	}

	/** Forgets every line read and reads the reader's line again, as once the
	 *  way blame reads them, or where the versions a diff shows hold them,
	 *  changes. */
	reread(): Promise<void> {
		this.#wanted = null;
		this.#ahead = [];
		this.#reads.clear();
		this.#forgotten += 1;

		const chosen = this.#current();
		if (chosen === null) return Promise.resolve();

		const { file, line, side, heard } = chosen;
		return this.#choose(file, line, side, heard);
	}

	/** Opens the commit that last changed the reader's line, or reads it again
	 *  where the read failed, as a press on its credit does. A change no commit
	 *  holds, and a line no credit names, have nothing to open. */
	open(onopen: (author: LineAuthor) => void): void {
		const answer = this.answer;
		if (answer.status === "ready" && answer.change.commit !== null)
			onopen(answer.change);
		else if (answer.status === "failed") void this.retry();
	}

	/** Whether this diff's lines can be credited and the reader has the credit on, so a line they move to is read. */
	get enabled(): boolean {
		return this.#enabled();
	}

	clear(): void {
		this.#chosen = null;
	}

	/** Forgets every line read and the reader's line, as once the files the diff
	 *  shows change and what was read of them no longer holds. */
	forget(): void {
		this.#chosen = null;
		this.#wanted = null;
		this.#ahead = [];
		this.#reads.clear();
		this.#forgotten += 1;
	}

	/** Which read a line is, with the whitespace setting it is read under.
	 *  Both halves of a file shown whole show one version, so the half is part
	 *  of it. */
	#keyOf(credited: CreditedLine, side: LineSide): string {
		return JSON.stringify([side, credited, this.#ignoreWhitespace()]);
	}

	#answerFor(chosen: Chosen): CreditAnswer {
		const read = this.#reads.get(chosen.version);
		return read !== undefined && covers(read, chosen.number)
			? foundAt(read, chosen.number)
			: LOADING;
	}

	#current(): Chosen | null {
		return this.#enabled() ? this.#chosen : null;
	}

	#read(chosen: Chosen): Promise<void> {
		if (this.#reads.get(chosen.version)?.status === "failed")
			this.#reads.delete(chosen.version);
		this.#wanted = chosen;
		return this.#keepReading();
	}

	/** Settles once nothing wanted is left unread, starting to read where no read
	 *  is under way. */
	#keepReading(): Promise<void> {
		if (this.#reading !== null) return this.#reading;

		const first = this.#next();
		if (first === null) return Promise.resolve();

		this.#reading = this.#readFrom(first);
		return this.#reading;
	}

	async #readFrom(first: ShownLines): Promise<void> {
		try {
			let span: ShownLines | null = first;
			while (span !== null) {
				const forgotten = this.#forgotten;
				const found = await this.#find(span);
				if (forgotten === this.#forgotten) this.#remember(readKey(span), found);

				span = this.#next();
			}
		} finally {
			this.#reading = null;
		}
	}

	/** The lines to read next, the reader's line before a version read ahead, or
	 *  null once nothing wanted is left unread. */
	#next(): ShownLines | null {
		if (!this.#enabled()) {
			this.#wanted = null;
			this.#ahead = [];
			return null;
		}

		const wanted = this.#wanted;
		this.#wanted = null;
		if (wanted !== null) {
			const read = this.#reads.get(wanted.version);
			if (read === undefined || !covers(read, wanted.number))
				return this.#withReadBefore(this.#spanOf(wanted));
		}

		const at = this.#ahead.findIndex((span) => !this.#holds(span));
		const next = this.#ahead[at];
		this.#ahead = next === undefined ? [] : this.#ahead.slice(at + 1);
		return next === undefined ? null : this.#withReadBefore(next);
	}

	/** Whether every line of `span` was read, or none of its version can be. */
	#holds(span: ShownLines): boolean {
		const read = this.#reads.get(readKey(span));
		if (read === undefined) return false;

		return covers(read, span.lines.first) && covers(read, span.lines.last);
	}

	/** The lines of the chosen line's version to read: every line the diff
	 *  shows of it and the chosen line, as one run, since one blame of the run
	 *  costs little more than a blame of the line. */
	#spanOf({ file, credited }: Chosen): ShownLines {
		const { rev: side, path, shownId } = credited;
		const line = { first: credited.line, last: credited.line };
		const ignoreWhitespace = this.#ignoreWhitespace();
		const version = versionKey(side, path);
		const shown = shownSpans(this.#sides(), file, ignoreWhitespace).find(
			(span) => versionKey(span.side, span.path) === version,
		);

		return {
			side,
			path,
			lines: shown === undefined ? line : joined(line, shown.lines),
			shownId,
			ignoreWhitespace,
		};
	}

	/** `span` with the lines read of its version before, since a read replaces
	 *  the one before it. */
	#withReadBefore(span: ShownLines): ShownLines {
		const before = this.#reads.get(readKey(span));
		if (before === undefined || before.status === "refused") return span;

		return { ...span, lines: joined(span.lines, before) };
	}

	async #find(span: ShownLines): Promise<VersionRead> {
		const { first, last } = span.lines;
		try {
			const credits = await this.#authors.creditsOf(span);
			if (credits.status === "refused") return credits;

			return { status: "credited", first, last, changes: credits.changes };
		} catch (e) {
			const message = errorMessage(e, "Could not read who changed it");
			const listRefused = e instanceof IgnoreListRefused;
			return { status: "failed", first, last, message, listRefused };
		}
	}

	#remember(version: string, read: VersionRead): void {
		this.#reads.delete(version);
		this.#reads.set(version, read);

		const oldest = this.#reads.keys().next().value;
		if (this.#reads.size > this.#capacity && oldest !== undefined)
			this.#reads.delete(oldest);
	}
}

/** Which version of a file, read under which whitespace setting, a read holds
 *  lines of. */
function readKey({
	side,
	path,
	shownId,
	ignoreWhitespace,
}: Omit<ShownLines, "lines">): string {
	return JSON.stringify([side, path, shownId, ignoreWhitespace]);
}

/** The smallest run of lines holding both `a` and `b`. */
function joined(
	a: ShownLines["lines"],
	b: ShownLines["lines"],
): ShownLines["lines"] {
	return {
		first: Math.min(a.first, b.first),
		last: Math.max(a.last, b.last),
	};
}

/** Whether `read` holds the line numbered `line` of its version. */
function covers(read: VersionRead, line: number): boolean {
	return read.status === "refused" || (read.first <= line && line <= read.last);
}

/** What `read`, which covers the line numbered `line`, found of it. */
function foundAt(read: VersionRead, line: number): Found {
	switch (read.status) {
		case "refused":
			return read;
		case "failed":
			return {
				status: "failed",
				message: read.message,
				listRefused: read.listRefused,
			};
		case "credited": {
			const change = read.changes[line - read.first];
			return change === undefined
				? {
						status: "failed",
						message: "git credited no line",
						listRefused: false,
					}
				: { status: "ready", change };
		}
	}
}

/** Who last changed a line and when, or that no commit holds its change yet. */
function lastChanged(change: LastChange): string {
	if (change.commit === null) return uncommittedLabel(change).toLowerCase();

	return `last changed by ${change.name}, ${exactLabel(change.time)}`;
}
