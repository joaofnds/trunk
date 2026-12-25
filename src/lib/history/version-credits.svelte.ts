import { SvelteMap } from "svelte/reactivity";
import type { OriginRefusal } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type { ShownLines } from "../files/shown-file.js";
import {
	IgnoreListRefused,
	type LastChange,
	type LineAuthors,
} from "./line-author.js";

export type CreditedVersion = Omit<ShownLines, "lines">;

export type Found =
	| { readonly status: "ready"; readonly change: LastChange }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "failed";
			readonly message: string;
			readonly listRefused: boolean;
	  };

type LinesRead =
	| {
			readonly status: "credited";
			readonly first: number;
			readonly last: number;
			readonly changes: readonly LastChange[];
	  }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "failed";
			readonly first: number;
			readonly last: number;
			readonly message: string;
			readonly listRefused: boolean;
	  };

interface Wanted {
	readonly span: ShownLines;
	readonly line: number;
}

export class VersionCredits {
	readonly #authors: LineAuthors;
	readonly #enabled: () => boolean;
	readonly #capacity: number;
	/** What each version's read found, the least recent first. */
	readonly #reads = new SvelteMap<string, LinesRead>();
	#wanted: Wanted | null = null;
	#ahead: readonly ShownLines[] = [];
	#reading: Promise<void> | null = null;
	#forgotten = 0;

	constructor(props: {
		authors: LineAuthors;
		enabled: () => boolean;
		capacity: number;
	}) {
		this.#authors = props.authors;
		this.#enabled = props.enabled;
		this.#capacity = props.capacity;
	}

	/** What was found of the line numbered `line` in `version`, or null while it
	 *  is unread. */
	at(version: CreditedVersion, line: number): Found | null {
		const read = this.#reads.get(readKey(version));
		if (read === undefined || !covers(read, line)) return null;

		return foundAt(read, line);
	}

	read(span: ShownLines, line: number): Promise<void> {
		const key = readKey(span);
		if (this.#reads.get(key)?.status === "failed") this.#reads.delete(key);
		this.#wanted = { span, line };

		return this.#keepReading();
	}

	readAhead(spans: readonly ShownLines[]): Promise<void> {
		this.#ahead = spans;

		return this.#keepReading();
	}

	forget(): void {
		this.#dropQueue();
		this.#reads.clear();
		this.#forgotten += 1;
	}

	#dropQueue(): void {
		this.#wanted = null;
		this.#ahead = [];
	}

	#keepReading(): Promise<void> {
		if (this.#reading !== null) return this.#reading;

		const first = this.#next();
		if (first === null) return Promise.resolve();

		this.#reading = this.#readFrom(first);
		return this.#reading;
	}

	async #readFrom(first: ShownLines): Promise<void> {
		try {
			let span: ShownLines | null = first;
			while (span !== null) {
				const forgotten = this.#forgotten;
				const found = await this.#find(span);
				if (forgotten === this.#forgotten) this.#remember(readKey(span), found);

				span = this.#next();
			}
		} finally {
			this.#reading = null;
		}
	}

	#next(): ShownLines | null {
		if (!this.#enabled()) {
			this.#dropQueue();
			return null;
		}

		const wanted = this.#wanted;
		this.#wanted = null;
		if (wanted !== null && this.at(wanted.span, wanted.line) === null) {
			return this.#withReadBefore(wanted.span);
		}

		const at = this.#ahead.findIndex((span) => !this.#holds(span));
		const next = this.#ahead[at];
		this.#ahead = next === undefined ? [] : this.#ahead.slice(at + 1);
		return next === undefined ? null : this.#withReadBefore(next);
	}

	/** Whether every line of `span` was read, or none of its version can be. */
	#holds(span: ShownLines): boolean {
		const read = this.#reads.get(readKey(span));
		if (read === undefined) return false;

		return covers(read, span.lines.first) && covers(read, span.lines.last);
	}

	/** `span` with the lines read of its version before, since a read replaces
	 *  the one before it. */
	#withReadBefore(span: ShownLines): ShownLines {
		const before = this.#reads.get(readKey(span));
		if (before === undefined || before.status === "refused") return span;

		return { ...span, lines: joined(span.lines, before) };
	}

	async #find(span: ShownLines): Promise<LinesRead> {
		const { first, last } = span.lines;
		try {
			const credits = await this.#authors.creditsOf(span);
			if (credits.status === "refused") return credits;

			return { status: "credited", first, last, changes: credits.changes };
		} catch (e) {
			const message = errorMessage(e, "Could not read who changed it");
			const listRefused = e instanceof IgnoreListRefused;
			return { status: "failed", first, last, message, listRefused };
		}
	}

	#remember(version: string, read: LinesRead): void {
		this.#reads.delete(version);
		this.#reads.set(version, read);

		const oldest = this.#reads.keys().next().value;
		if (this.#reads.size > this.#capacity && oldest !== undefined) {
			this.#reads.delete(oldest);
		}
	}
}

export function joined(
	a: ShownLines["lines"],
	b: ShownLines["lines"],
): ShownLines["lines"] {
	return {
		first: Math.min(a.first, b.first),
		last: Math.max(a.last, b.last),
	};
}

export function sameCreditedVersion(
	a: CreditedVersion,
	b: CreditedVersion,
): boolean {
	return readKey(a) === readKey(b);
}

function readKey({
	side,
	path,
	shownId,
	ignoreWhitespace,
}: CreditedVersion): string {
	return JSON.stringify([side, path, shownId, ignoreWhitespace]);
}

function covers(read: LinesRead, line: number): boolean {
	return read.status === "refused" || (read.first <= line && line <= read.last);
}

function foundAt(read: LinesRead, line: number): Found {
	if (read.status === "refused") return read;

	if (read.status === "failed") {
		const { message, listRefused } = read;
		return { status: "failed", message, listRefused };
	}

	const change = read.changes[line - read.first];
	return change === undefined
		? { status: "failed", message: "git credited no line", listRefused: false }
		: { status: "ready", change };
}
