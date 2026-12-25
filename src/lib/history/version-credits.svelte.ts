import { SvelteMap } from "svelte/reactivity";
import type { OriginRefusal } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type { ShownLines } from "../files/shown-file.js";
import {
	IgnoreListRefused,
	type LastChange,
	type LineAuthors,
} from "./line-author.js";

/** One version of a file, with the whitespace setting it is read under. */
export type CreditedVersion = Omit<ShownLines, "lines">;

/** What reading a line's author found: its last change, or why no line of its
 *  file can be credited. A read fails with git's message, and says whether git
 *  refused an ignore list, which a blame without the lists gets past. */
export type Found =
	| { readonly status: "ready"; readonly change: LastChange }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "failed";
			readonly message: string;
			readonly listRefused: boolean;
	  };

/** What reading lines of one version of a file found: who last changed each
 *  line from `first` to `last`, why no line of it can be credited, or why the
 *  read of those lines failed. */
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

/** Lines to read for the line the reader is on. */
interface Wanted {
	readonly span: ShownLines;
	readonly line: number;
}

/**
 * Who last changed the lines of each version of a file read so far. One read
 * runs at a time, and what is asked for while it runs waits for it, so moving
 * quickly into a version nobody read yet reads it once.
 */
export class VersionCredits {
	readonly #authors: LineAuthors;
	readonly #enabled: () => boolean;
	readonly #capacity: number;
	/** What each version's read found, the least recent first. */
	readonly #reads = new SvelteMap<string, LinesRead>();
	#wanted: Wanted | null = null;
	/** The versions to read before the reader is on a line of them, the first to
	 *  read first. */
	#ahead: readonly ShownLines[] = [];
	#reading: Promise<void> | null = null;
	/** How often it forgot what it read, so a read begun before it forgot keeps
	 *  nothing it found. */
	#forgotten = 0;

	constructor(props: {
		authors: LineAuthors;
		enabled: () => boolean;
		/** How many versions' reads are kept for a reader returning to one. */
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

	/** Reads `span` for the line numbered `line` in it, before any version still
	 *  to read ahead and in place of a line asked for before, and settles once
	 *  everything asked for is read. A read of it that failed is made again. */
	read(span: ShownLines, line: number): Promise<void> {
		const key = readKey(span);
		if (this.#reads.get(key)?.status === "failed") this.#reads.delete(key);
		this.#wanted = { span, line };

		return this.#keepReading();
	}

	/** Reads `spans` in order, in place of any others still to read ahead. */
	readAhead(spans: readonly ShownLines[]): Promise<void> {
		this.#ahead = spans;

		return this.#keepReading();
	}

	/** Forgets what was read, and drops what is still to read. */
	forget(): void {
		this.#dropQueue();
		this.#reads.clear();
		this.#forgotten += 1;
	}

	#dropQueue(): void {
		this.#wanted = null;
		this.#ahead = [];
	}

	/** Settles once nothing asked for is left unread, starting to read where no
	 *  read is under way. */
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

	/** The lines to read next, the reader's before a version read ahead, or null
	 *  once nothing asked for is left unread. */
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

/** The smallest run of lines holding both `a` and `b`. */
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

/** Whether `read` holds the line numbered `line` of its version. */
function covers(read: LinesRead, line: number): boolean {
	return read.status === "refused" || (read.first <= line && line <= read.last);
}

/** What `read`, which covers the line numbered `line`, found of it. */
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
