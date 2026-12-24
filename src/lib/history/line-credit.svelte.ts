import type { DiffLine, FileDiff } from "../command-replies.js";
import type { DiffSides } from "../files/diff-sides.js";
import {
	creditedLine,
	type LineSide,
	type ShownLines,
	shownSpans,
	versionKey,
} from "../files/shown-file.js";
import { exactLabel } from "../relative-time.js";
import {
	type LastChange,
	type LineAuthor,
	type LineAuthors,
	refusalDetail,
	uncommittedLabel,
} from "./line-author.js";
import {
	type CreditedVersion,
	type Found,
	joined,
	sameVersion,
	VersionCredits,
} from "./version-credits.svelte.js";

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
	/** Which version of which file holds the line. */
	readonly version: CreditedVersion;
	/** The line's number in that version. */
	readonly number: number;
	/** Whether a screen reader hears its credit, which a line the pointer only
	 *  moves onto keeps quiet. */
	readonly heard: boolean;
}

/**
 * The line the reader is on in a diff, and who last changed it. The first line
 * chosen in a version of a file reads every line the diff shows of that version
 * in one blame, so moving to another line answers at once, as an editor that
 * blames the whole file does. A file read ahead answers its first line at once
 * too. With the credit turned off nothing is read and no line is marked.
 */
export class LineCredit {
	readonly #credits: VersionCredits;
	readonly #enabled: () => boolean;
	readonly #sides: () => DiffSides;
	readonly #ignoreWhitespace: () => boolean;
	readonly #leaveListsOut: () => void;
	#chosen = $state.raw<Chosen | null>(null);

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
		this.#credits = new VersionCredits(props);
		this.#enabled = props.enabled;
		this.#sides = props.sides;
		this.#ignoreWhitespace = props.ignoreWhitespace;
		this.#leaveListsOut = props.leaveListsOut;
	}

	/** Whether this diff's lines can be credited and the reader has the credit on, so a line they move to is read. */
	get enabled(): boolean {
		return this.#enabled();
	}

	get answer(): CreditAnswer {
		const chosen = this.#current();
		if (chosen === null) return NONE;

		return this.#credits.at(chosen.version, chosen.number) ?? LOADING;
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

	/** What a screen reader hears once the reader's line is read. */
	get news(): string {
		const chosen = this.#current();
		const answer = this.answer;
		if (!chosen?.heard) return "";

		const where = `${chosen.side === "old" ? "Before" : "After"}, line ${chosen.number}`;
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

	/** Whether `line`, shown on `side` of `file`, is the reader's line. */
	isCurrent(file: FileDiff, line: DiffLine, side: LineSide): boolean {
		const chosen = this.#current();
		if (chosen === null || chosen.side !== side) return false;

		const place = this.#placeOf(file, line, side);
		return (
			place !== null &&
			place.number === chosen.number &&
			sameVersion(place.version, chosen.version)
		);
	}

	/** Makes `line`, shown on `side` of `file`, the reader's line, and settles
	 *  once its author and any line chosen after it are read. */
	choose(file: FileDiff, line: DiffLine, side: LineSide): Promise<void> {
		return this.#choose({ file, line, side, heard: true });
	}

	/** Makes the line the pointer is on the reader's line, as `choose` does,
	 *  without telling a screen reader, since that line follows the pointer
	 *  rather than a choice. */
	point(file: FileDiff, line: DiffLine, side: LineSide): Promise<void> {
		return this.#choose({ file, line, side, heard: false });
	}

	/** Reads who last changed every line the diff shows of `file` before the
	 *  reader is on one, the version after the change first, in place of any other
	 *  file still to read ahead. A line the reader chooses meanwhile is read before
	 *  the rest. */
	readAhead(file: FileDiff): Promise<void> {
		if (!this.#enabled()) return Promise.resolve();

		const spans = shownSpans(this.#sides(), file, this.#ignoreWhitespace());
		return this.#credits.readAhead(spans.reverse());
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
		this.#credits.forget();

		const chosen = this.#current();
		return chosen === null ? Promise.resolve() : this.#choose(chosen);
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

	clear(): void {
		this.#chosen = null;
	}

	/** Forgets every line read and the reader's line, as once the files the diff
	 *  shows change and what was read of them no longer holds. */
	forget(): void {
		this.clear();
		this.#credits.forget();
	}

	#current(): Chosen | null {
		return this.#enabled() ? this.#chosen : null;
	}

	#choose({
		file,
		line,
		side,
		heard,
	}: Omit<Chosen, "version" | "number">): Promise<void> {
		if (!this.#enabled()) return Promise.resolve();

		const place = this.#placeOf(file, line, side);
		if (place === null) {
			this.clear();
			return Promise.resolve();
		}

		const chosen = { file, line, side, heard, ...place };
		this.#chosen = chosen;
		const found = this.#credits.at(chosen.version, chosen.number);
		if (found?.status === "ready" || found?.status === "refused")
			return Promise.resolve();

		return this.#read(chosen);
	}

	/** Where `line` stands in the version its side shows, or null where no
	 *  version holds it. */
	#placeOf(
		file: FileDiff,
		line: DiffLine,
		side: LineSide,
	): Pick<Chosen, "version" | "number"> | null {
		const credited = creditedLine(this.#sides(), file, line, side);
		if (credited === null) return null;

		return {
			version: {
				side: credited.rev,
				path: credited.path,
				shownId: credited.shownId,
				ignoreWhitespace: this.#ignoreWhitespace(),
			},
			number: credited.line,
		};
	}

	/** Reads every line the diff shows of the chosen line's version and that
	 *  line, as one run, since one blame of the run costs little more than a
	 *  blame of the line. */
	#read({ file, version, number }: Chosen): Promise<void> {
		const key = versionKey(version.side, version.path);
		const shown = shownSpans(
			this.#sides(),
			file,
			version.ignoreWhitespace,
		).find((span) => versionKey(span.side, span.path) === key);
		const line = { first: number, last: number };
		const lines: ShownLines["lines"] =
			shown === undefined ? line : joined(line, shown.lines);

		return this.#credits.read({ ...version, lines }, number);
	}
}

/** Who last changed a line and when, or that no commit holds its change yet. */
function lastChanged(change: LastChange): string {
	if (change.commit === null) return uncommittedLabel(change).toLowerCase();

	return `last changed by ${change.name}, ${exactLabel(change.time)}`;
}
