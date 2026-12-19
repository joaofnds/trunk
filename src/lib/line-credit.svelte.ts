import { SvelteMap } from "svelte/reactivity";
import {
	type CreditSource,
	creditSource,
	type DiffSides,
	type Layers,
	type LineSide,
} from "./blame-target.js";
import { errorMessage } from "./error-report.js";
import {
	IgnoreListRefused,
	type LastChange,
	type LineAuthor,
	type LineAuthors,
	UNSTAGED_CHANGE,
	uncommittedName,
} from "./line-author.js";
import { exactLabel } from "./relative-time.js";
import type { DiffLine, FileDiff } from "./types.js";

/** What reading a line's author found. A read fails with git's message, and
 *  says whether git refused an ignore list, which a blame without the lists
 *  gets past. */
type Found =
	| { readonly status: "ready"; readonly change: LastChange }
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
	readonly source: CreditSource;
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
	readonly #layers: (file: FileDiff) => Layers;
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
		/** What the index and the working tree change in a file, which place
		 *  a line of the file shown whole in the index. */
		layers: (file: FileDiff) => Layers;
		/** How many lines' reads are kept for a reader returning to one. */
		capacity: number;
		/** Blames without the ignore lists, as a retry does where git refused
		 *  one. */
		leaveListsOut: () => void;
	}) {
		this.#authors = props.authors;
		this.#enabled = props.enabled;
		this.#sides = props.sides;
		this.#layers = props.layers;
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

		const source = creditSource(
			this.#sides(),
			file,
			line,
			side,
			this.#layers(file),
		);
		return source !== null && keyOf(source, side) === chosen.key;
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

		const source = creditSource(
			this.#sides(),
			file,
			line,
			side,
			this.#layers(file),
		);
		const number = side === "old" ? line.old_lineno : line.new_lineno;
		if (source === null || number === null) {
			this.#chosen = null;
			return Promise.resolve();
		}

		const key = keyOf(source, side);
		const chosen = { file, line, side, number, source, key, heard };
		this.#chosen = chosen;
		if (this.#found.get(chosen.key)?.status === "ready")
			return Promise.resolve();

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
	 *  holds has nothing to open. */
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
				const { key, source } = this.#wanted;
				this.#wanted = null;
				const forgotten = this.#forgotten;

				const found = await this.#find(source);
				if (forgotten === this.#forgotten) this.#remember(key, found);
			}
		} finally {
			this.#reading = null;
		}
	}

	async #find(source: CreditSource): Promise<Found> {
		if (source.kind === "unstaged")
			return { status: "ready", change: UNSTAGED_CHANGE };

		try {
			return { status: "ready", change: await this.#authors.authorOf(source) };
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

/** Which line a read is of. Both halves of a split read a line the index
 *  holds from the index, so the half is part of it. */
function keyOf(source: CreditSource, side: LineSide): string {
	return JSON.stringify([side, source]);
}

/** Who last changed a line and when, or that no commit holds its change yet. */
function lastChanged(change: LastChange): string {
	if (change.commit === null)
		return `${uncommittedName(change).toLowerCase()}, ${change.layer}`;

	return `last changed by ${change.name}, ${exactLabel(change.time)}`;
}
