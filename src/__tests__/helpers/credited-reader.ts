import type { DiffSides } from "../../lib/files/diff-sides.js";
import type { ShownLines } from "../../lib/files/shown-file.js";
import { LineCredit } from "../../lib/history/line-credit.svelte.js";
import { FakeLineAuthors } from "./fake-line-authors.js";

export const COMMIT_SIDES: DiffSides = {
	before: { type: "commit", oid: "decade0000000000000000000000000000000000" },
	after: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
};

export class CreditedReader {
	readonly authors = new FakeLineAuthors();
	readonly credit: LineCredit;
	readonly #sides: DiffSides;
	enabled = true;
	ignoreWhitespace = false;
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

	get linesRead(): ShownLines["lines"][] {
		return this.authors.asked.map(({ lines }) => lines);
	}

	open(): string[] {
		const opened: string[] = [];
		this.credit.open(({ name }) => opened.push(name));

		return opened;
	}
}
