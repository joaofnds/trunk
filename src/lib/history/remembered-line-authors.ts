import type { ShownLines } from "../files/shown-file.js";
import { keepRecent } from "../recent-entries.js";
import type { Credits, LineAuthors } from "./line-author.js";

export class RememberedLineAuthors implements LineAuthors {
	readonly #authors: LineAuthors;
	readonly #capacity: number;
	/** The reads by the lines they were asked for, the least recent first. */
	readonly #reads = new Map<string, Promise<Credits>>();

	constructor(authors: LineAuthors, capacity: number) {
		this.#authors = authors;
		this.#capacity = capacity;
	}

	creditsOf(shown: ShownLines): Promise<Credits> {
		const key = JSON.stringify(shown);
		const read = this.#reads.get(key) ?? this.#read(key, shown);
		keepRecent(this.#reads, { key, value: read }, this.#capacity);

		return read;
	}

	forget(): void {
		this.#reads.clear();
	}

	#read(key: string, shown: ShownLines): Promise<Credits> {
		const read = this.#authors.creditsOf(shown);
		read.catch(() => {
			if (this.#reads.get(key) === read) this.#reads.delete(key);
		});
		return read;
	}
}
