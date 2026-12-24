import { SvelteMap } from "svelte/reactivity";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError } from "../invoke.js";

export interface Write {
	readonly name: string;
	readonly shownIn: string;
	/** A commit made twice is two commits, so its note outranks a repeatable
	 *  one's. */
	readonly repeatable: boolean;
}

export const COMMIT: Write = {
	name: "your commit",
	shownIn: "The history",
	repeatable: false,
};
export const AMEND: Write = {
	name: "your amend",
	shownIn: "The history",
	repeatable: false,
};
export const STAGING: Write = {
	name: "staging",
	shownIn: "The staging panel",
	repeatable: true,
};
export const UNSTAGING: Write = {
	name: "unstaging",
	shownIn: "The staging panel",
	repeatable: true,
};
export const DISCARD: Write = {
	name: "the discard",
	shownIn: "The staging panel",
	repeatable: true,
};

export interface Unconfirmed {
	readonly says: string;
	readonly next: string;
}

export function unconfirmed(
	machine: string,
	write: Write,
	connected: boolean,
): Unconfirmed {
	const maybe = "It may or may not have been made.";

	return {
		says: `The connection to ${machine} ended before ${write.name} was confirmed.`,
		next: connected
			? `${maybe} ${write.shownIn} shows which; Trunk did not send it again.`
			: `${maybe} ${write.shownIn} shows which once ${machine} answers; Trunk will not send it again by itself.`,
	};
}

export interface FailedWrite {
	readonly repoPath: string;
	readonly write: Write;
	readonly rejection: unknown;
	readonly fallback: string;
}

/** The last write each repository's machine never confirmed. */
export class UnconfirmedWrites {
	readonly #writes = new SvelteMap<string, Write>();

	of(repoPath: string): Write | null {
		return this.#writes.get(repoPath) ?? null;
	}

	hold(repoPath: string, write: Write): void {
		const held = this.#writes.get(repoPath);
		if (held && !held.repeatable && write.repeatable) return;

		this.#writes.set(repoPath, write);
	}

	dismiss(repoPath: string): void {
		this.#writes.delete(repoPath);
	}

	clear(): void {
		this.#writes.clear();
	}
}

/** A write whose connection ended before it was answered may have been made,
 *  so a toast saying it failed would be wrong. */
export function reportWriteFailure(
	writes: UnconfirmedWrites | undefined,
	{ repoPath, write, rejection, fallback }: FailedWrite,
): void {
	const ended =
		isTrunkError(rejection) && rejection.code === "connection_ended";
	if (writes && ended) {
		writes.hold(repoPath, write);
		return;
	}

	reportErrorToast(rejection, fallback);
}
