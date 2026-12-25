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
	sameCreditedVersion,
	VersionCredits,
} from "./version-credits.svelte.js";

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
	readonly version: CreditedVersion;
	readonly number: number;
	readonly heard: boolean;
}

/** The first line chosen in a version of a file reads every line the diff
 *  shows of that version in one blame, so moving to another line answers at
 *  once. */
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
		ignoreWhitespace: () => boolean;
		capacity: number;
		leaveListsOut: () => void;
	}) {
		this.#credits = new VersionCredits(props);
		this.#enabled = props.enabled;
		this.#sides = props.sides;
		this.#ignoreWhitespace = props.ignoreWhitespace;
		this.#leaveListsOut = props.leaveListsOut;
	}

	get enabled(): boolean {
		return this.#enabled();
	}

	get answer(): CreditAnswer {
		const chosen = this.#current();
		if (chosen === null) return NONE;

		return this.#credits.at(chosen.version, chosen.number) ?? LOADING;
	}

	get chosenLine(): {
		file: FileDiff;
		side: LineSide;
		number: number;
	} | null {
		const chosen = this.#current();
		if (chosen === null) return null;

		return { file: chosen.file, side: chosen.side, number: chosen.number };
	}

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

	isCurrent(file: FileDiff, line: DiffLine, side: LineSide): boolean {
		const chosen = this.#current();
		if (chosen === null || chosen.side !== side) return false;

		const place = this.#placeOf(file, line, side);
		return (
			place !== null &&
			place.number === chosen.number &&
			sameCreditedVersion(place.version, chosen.version)
		);
	}

	choose(file: FileDiff, line: DiffLine, side: LineSide): Promise<void> {
		return this.#choose({ file, line, side, heard: true });
	}

	/** A screen reader is not told, since this line follows the pointer rather
	 *  than a choice. */
	point(file: FileDiff, line: DiffLine, side: LineSide): Promise<void> {
		return this.#choose({ file, line, side, heard: false });
	}

	readAhead(file: FileDiff): Promise<void> {
		if (!this.#enabled()) return Promise.resolve();

		const spans = shownSpans(this.#sides(), file, this.#ignoreWhitespace());
		return this.#credits.readAhead(spans.reverse());
	}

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

	reread(): Promise<void> {
		this.#credits.forget();

		const chosen = this.#current();
		return chosen === null ? Promise.resolve() : this.#choose(chosen);
	}

	open(onopen: (author: LineAuthor) => void): void {
		const answer = this.answer;
		if (answer.status === "ready" && answer.change.commit !== null) {
			onopen(answer.change);
		} else if (answer.status === "failed") {
			void this.retry();
		}
	}

	clear(): void {
		this.#chosen = null;
	}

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
		if (found?.status === "ready" || found?.status === "refused") {
			return Promise.resolve();
		}

		return this.#read(chosen);
	}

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

	/** One run, since one blame of the run costs little more than a blame of
	 *  the line. */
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

function lastChanged(change: LastChange): string {
	if (change.commit === null) return uncommittedLabel(change).toLowerCase();

	return `last changed by ${change.name}, ${exactLabel(change.time)}`;
}
