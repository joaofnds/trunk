import type { ShownLines } from "../files/shown-file.js";
import type { Credits, LineAuthors } from "./line-author.js";

/** Remembers the authors of the lines it read, so the line credit and the blame
 *  column of one diff ask git once for the same lines. */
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
		this.#reads.delete(key);
		this.#reads.set(key, read);

		const oldest = this.#reads.keys().next().value;
		if (this.#reads.size > this.#capacity && oldest !== undefined) {
			this.#reads.delete(oldest);
		}

		return read;
	}

	/** Forgets every line read, as once what git credits them to can differ. */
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
