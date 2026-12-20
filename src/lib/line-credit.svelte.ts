import { SvelteMap } from "svelte/reactivity";
import { errorMessage } from "./error-report.js";
import {
	IgnoreListRefused,
	type LastChange,
	type LineAuthor,
	type LineAuthors,
	type Refusal,
	refusalDetail,
	uncommittedLabel,
} from "./line-author.js";
import { exactLabel } from "./relative-time.js";
import {
	type CreditedLine,
	creditedLine,
	type DiffSides,
	type LineSide,
	type ShownLines,
} from "./shown-file.js";
import type { DiffLine, FileDiff } from "./types.js";

/** What reading a line's author found: its last change, or why no line of its
 *  file can be credited. A read fails with git's message, and says whether git
 *  refused an ignore list, which a blame without the lists gets past. */
type Found =
	| { readonly status: "ready"; readonly change: LastChange }
	| { readonly status: "refused"; readonly reason: Refusal }
	| {
			readonly status: "failed";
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
	/** The line's number in the version its side shows. */
	readonly number: number;
	readonly span: ShownLines;
	readonly key: string;
	/** Whether a screen reader hears its credit, which a line the pointer only
	 *  rests on keeps quiet. */
	readonly heard: boolean;
}

/**
 * The line the reader is on in a diff, and who last changed it. One read runs at a
 * time, and a line chosen while it runs waits for it, so moving quickly through a
 * file reads the line the reader stops on and not every line on the way. With the
 * credit turned off nothing is read and no line is marked.
 */
export class LineCredit {
	readonly #authors: LineAuthors;
	readonly #enabled: () => boolean;
	readonly #sides: () => DiffSides;
	readonly #ignoreWhitespace: () => boolean;
	readonly #capacity: number;
	readonly #leaveListsOut: () => void;
	#chosen = $state.raw<Chosen | null>(null);
	/** What each read found, the least recent first. */
	readonly #found = new SvelteMap<string, Found>();
	#wanted: Chosen | null = null;
	#reading: Promise<void> | null = null;
	/** How often it forgot what it read, so a read begun before it forgot keeps
	 *  nothing it found. */
	#forgotten = 0;
	/** The row drawing the credit beside its line, if one has room for it. */
	#drawingRow = $state.raw<object | null>(null);

	constructor(props: {
		authors: LineAuthors;
		enabled: () => boolean;
		sides: () => DiffSides;
		/** Whether the diff ignores whitespace, which decides the lines an
		 *  uncommitted change wrote. */
		ignoreWhitespace: () => boolean;
		/** How many lines' reads are kept for a reader returning to one. */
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

		return this.#found.get(chosen.key) ?? LOADING;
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

	/** Makes the line the pointer rests on the reader's line, as `choose` does,
	 *  without telling a screen reader, since that line follows the pointer
	 *  rather than a choice. */
	point(file: FileDiff, line: DiffLine, side: LineSide): Promise<void> {
		return this.#choose(file, line, side, false);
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

		const span = {
			side: credited.rev,
			path: credited.path,
			lines: { first: credited.line, last: credited.line },
			shownId: credited.shownId,
			ignoreWhitespace: this.#ignoreWhitespace(),
		};
		const key = this.#keyOf(credited, side);
		const number = credited.line;
		const chosen = { file, line, side, number, span, key, heard };
		this.#chosen = chosen;
		const found = this.#found.get(chosen.key)?.status;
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

		const found = this.#found.get(chosen.key);
		if (found?.status === "failed" && found.listRefused) {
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
		this.#found.clear();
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
		this.#found.clear();
		this.#forgotten += 1;
	}

	/** Whether a row draws the credit beside its line, so nothing else should. */
	get drawnInRow(): boolean {
		return this.#drawingRow !== null;
	}

	/** Says whether `row` draws the credit beside its line. A row that lets go
	 *  of it leaves alone a row that took it since. */
	drawInRow(row: object, drawn: boolean): void {
		if (drawn) this.#drawingRow = row;
		else if (this.#drawingRow === row) this.#drawingRow = null;
	}

	/** Which read a line is, with the whitespace setting it is read under.
	 *  Both halves of a file shown whole show one version, so the half is part
	 *  of it. */
	#keyOf(credited: CreditedLine, side: LineSide): string {
		return JSON.stringify([side, credited, this.#ignoreWhitespace()]);
	}

	#current(): Chosen | null {
		return this.#enabled() ? this.#chosen : null;
	}

	#read(chosen: Chosen): Promise<void> {
		this.#found.delete(chosen.key);
		this.#wanted = chosen;
		this.#reading ??= this.#readWanted();
		return this.#reading;
	}

	async #readWanted(): Promise<void> {
		try {
			while (this.#wanted !== null) {
				const { key, span } = this.#wanted;
				this.#wanted = null;
				const forgotten = this.#forgotten;

				const found = await this.#find(span);
				if (forgotten === this.#forgotten) this.#remember(key, found);
			}
		} finally {
			this.#reading = null;
		}
	}

	async #find(span: ShownLines): Promise<Found> {
		try {
			const credits = await this.#authors.creditsOf(span);
			if (credits.status === "refused") return credits;

			const [change] = credits.changes;
			if (change === undefined) throw new Error("git credited no line");
			return { status: "ready", change };
		} catch (e) {
			const message = errorMessage(e, "Could not read who changed it");
			const listRefused = e instanceof IgnoreListRefused;
			return { status: "failed", message, listRefused };
		}
	}

	#remember(key: string, found: Found): void {
		this.#found.set(key, found);

		const oldest = this.#found.keys().next().value;
		if (this.#found.size > this.#capacity && oldest !== undefined)
			this.#found.delete(oldest);
	}
}

/** Who last changed a line and when, or that no commit holds its change yet. */
function lastChanged(change: LastChange): string {
	if (change.commit === null) return uncommittedLabel(change).toLowerCase();

	return `last changed by ${change.name}, ${exactLabel(change.time)}`;
}
