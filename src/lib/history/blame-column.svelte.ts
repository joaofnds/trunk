import type { DiffLine, FileDiff, OriginRefusal } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type { DiffSides } from "../files/diff-sides.js";
import {
	creditedLine,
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

export interface ShownLine {
	readonly line: DiffLine;
	readonly side: LineSide;
}

export type BlameCell =
	| { readonly kind: "start"; readonly change: LastChange }
	| { readonly kind: "continued"; readonly change: LastChange }
	| {
			readonly kind: "refused";
			readonly reason: OriginRefusal;
			readonly starts: boolean;
	  }
	| { readonly kind: "none" };

interface BlameFailure {
	readonly message: string;
	readonly listRefused: boolean;
}

type BlameColumnStatus =
	| { readonly kind: "closed" }
	| { readonly kind: "loading" }
	| { readonly kind: "ready" }
	| ({ readonly kind: "failed" } & BlameFailure);

interface VersionCredits {
	readonly first: number;
	readonly credits: Credits;
}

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
			Array.from(this.#read?.values() ?? []).flatMap(({ credits }) =>
				credits.status === "credited" ? authorsOf(credits.changes) : [],
			),
		),
	);
	#reading: object | null = null;

	constructor(props: {
		authors: LineAuthors;
		sides: () => DiffSides;
		ignoreWhitespace: () => boolean;
	}) {
		this.#authors = props.authors;
		this.#sides = props.sides;
		this.#ignoreWhitespace = props.ignoreWhitespace;
	}

	get status(): BlameColumnStatus {
		return this.#status;
	}

	get pointed(): string | null {
		return this.#pointed;
	}

	point(author: string | null): void {
		this.#pointed = author;
	}

	colorOf(author: string): number | undefined {
		return this.#colors.get(author);
	}

	get file(): FileDiff | null {
		return this.#file;
	}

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

	cells(rows: readonly (ShownLine | null)[]): BlameCell[] {
		let previous: Credit | null = null;

		return rows.map((row) => {
			const credit = row === null ? null : this.#creditOf(row);
			const continues =
				credit !== null && previous !== null && sameRun(previous, credit);
			previous = credit;

			if (credit === null) return { kind: "none" };
			if (credit.kind === "refused") {
				return { kind: "refused", reason: credit.reason, starts: !continues };
			}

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
		if (credits.status === "refused") {
			return { kind: "refused", reason: credits.reason, side };
		}

		const change = credits.changes[credited.line - version.first];
		return change === undefined ? null : { kind: "change", change, side };
	}
}

function authorsOf(changes: readonly LastChange[]): string[] {
	return changes.flatMap((change) =>
		change.commit === null ? [] : [change.name],
	);
}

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

/** A run ends where the rows move to the other side of the change, since a
 *  removed line and the line beside it come from different versions of the
 *  file. */
function sameRun(previous: Credit, next: Credit): boolean {
	return creditKey(previous) === creditKey(next) && previous.side === next.side;
}

function creditKey(credit: Credit): string {
	if (credit.kind === "refused") return `refused:${credit.reason}`;

	const { change } = credit;
	return change.commit ?? change.change;
}
