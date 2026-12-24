import type { DiffSides } from "../../lib/files/diff-sides.js";
import type { ShownLines } from "../../lib/files/shown-file.js";
import { LineCredit } from "../../lib/history/line-credit.svelte.js";
import { FakeLineAuthors } from "./fake-line-authors.js";

export const COMMIT_SIDES: DiffSides = {
	before: { type: "commit", oid: "decade0000000000000000000000000000000000" },
	after: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
};

/** A credit over seeded authors, in a diff whose settings the test changes, by
 *  default a commit's. */
export class CreditedReader {
	readonly authors = new FakeLineAuthors();
	readonly credit: LineCredit;
	readonly #sides: DiffSides;
	enabled = true;
	ignoreWhitespace = false;
	/** How often the credit asked to blame without the ignore lists. */
	listsLeftOut = 0;

	constructor({ sides = COMMIT_SIDES, capacity = 100 } = {}) {
		this.#sides = sides;
		this.credit = new LineCredit({
			authors: this.authors,
			enabled: () => this.enabled,
			sides: () => this.#sides,
			ignoreWhitespace: () => this.ignoreWhitespace,
			capacity,
			leaveListsOut: () => {
				this.listsLeftOut += 1;
			},
		});
	}

	/** The lines of each read, in order. */
	get linesRead(): ShownLines["lines"][] {
		return this.authors.asked.map(({ lines }) => lines);
	}

	/** The authors an open of the reader's line leads to. */
	open(): string[] {
		const opened: string[] = [];
		this.credit.open(({ name }) => opened.push(name));
		return opened;
	}
}
