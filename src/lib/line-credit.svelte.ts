import { SvelteMap } from "svelte/reactivity";
import {
	type BlameTarget,
	blameTarget,
	type DiffSides,
	type LineSide,
} from "./blame-target.js";
import { errorMessage } from "./error-report.js";
import type { LineAuthor, LineAuthors } from "./line-author.js";
import { exactLabel } from "./relative-time.js";
import type { DiffLine, FileDiff } from "./types.js";

/** What reading a line's author found. */
type Found =
	| { readonly status: "ready"; readonly author: LineAuthor }
	| { readonly status: "failed"; readonly message: string };

/** What the credit of the reader's line holds now. */
export type CreditAnswer =
	| { readonly status: "none" }
	| { readonly status: "loading" }
	| Found;

const NONE: CreditAnswer = { status: "none" };
const LOADING: CreditAnswer = { status: "loading" };

interface Chosen {
	readonly file: FileDiff;
	readonly side: LineSide;
	readonly target: BlameTarget;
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
	readonly #capacity: number;
	#chosen = $state.raw<Chosen | null>(null);
	/** What each read found, the least recent first. */
	readonly #found = new SvelteMap<string, Found>();
	#wanted: Chosen | null = null;
	#reading: Promise<void> | null = null;
	/** The row drawing the credit beside its line, if one has room for it. */
	#drawingRow = $state.raw<object | null>(null);

	constructor(props: {
		authors: LineAuthors;
		enabled: () => boolean;
		sides: () => DiffSides;
		/** How many lines' reads are kept for a reader returning to one. */
		capacity: number;
	}) {
		this.#authors = props.authors;
		this.#enabled = props.enabled;
		this.#sides = props.sides;
		this.#capacity = props.capacity;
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

		return { file: chosen.file, side: chosen.side, number: chosen.target.line };
	}

	/** Whether `line`, shown on `side` of `file`, is the reader's line. */
	isCurrent(file: FileDiff, line: DiffLine, side: LineSide): boolean {
		const chosen = this.#current();
		if (chosen === null) return false;

		const target = blameTarget(this.#sides(), file, line, side);
		return target !== null && keyOf(target) === chosen.key;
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

		const target = blameTarget(this.#sides(), file, line, side);
		if (target === null) {
			this.#chosen = null;
			return Promise.resolve();
		}

		const chosen = { file, side, target, key: keyOf(target), heard };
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
				return `${where}, last changed by ${answer.author.name}, ${exactLabel(answer.author.time)}`;
			case "failed":
				return `${where}, could not read who last changed it: ${answer.message}`;
			default:
				return "";
		}
	}

	/** Reads the reader's line again, as after a read that failed. */
	retry(): Promise<void> {
		const chosen = this.#current();
		if (chosen === null) return Promise.resolve();

		return this.#read(chosen);
	}

	/** Opens who last changed the reader's line, or reads it again where the
	 *  read failed, as a press on its credit does. */
	open(onopen: (author: LineAuthor) => void): void {
		const answer = this.answer;
		if (answer.status === "ready") onopen(answer.author);
		else if (answer.status === "failed") void this.retry();
	}

	/** Whether this diff's lines can be credited and the reader has the credit on, so a line they move to is read. */
	get enabled(): boolean {
		return this.#enabled();
	}

	clear(): void {
		this.#chosen = null;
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
				const { key, target } = this.#wanted;
				this.#wanted = null;

				this.#remember(key, await this.#find(target));
			}
		} finally {
			this.#reading = null;
		}
	}

	async #find(target: BlameTarget): Promise<Found> {
		try {
			return { status: "ready", author: await this.#authors.authorOf(target) };
		} catch (e) {
			const message = errorMessage(e, "Could not read who changed it");
			return { status: "failed", message };
		}
	}

	#remember(key: string, found: Found): void {
		this.#found.set(key, found);

		const oldest = this.#found.keys().next().value;
		if (this.#found.size > this.#capacity && oldest !== undefined)
			this.#found.delete(oldest);
	}
}

function keyOf(target: BlameTarget): string {
	return JSON.stringify([target.commit, target.path, target.line]);
}
