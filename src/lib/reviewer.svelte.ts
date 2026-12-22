// The person at the keyboard, as the review draws them beside their comments.
// The repo view provides it from the repository's `user.name`, so a card or a
// reply anywhere under it shows the same face without being handed it.

import { getContext, setContext } from "svelte";
import { safeInvoke } from "./invoke.js";

export interface Reviewer {
	/** The first letters of the first and last words of the name, or null
	 *  while the name is unknown or unset. */
	readonly initials: string | null;
}

/** The context key, exported for a test that renders under a known reviewer. */
export const REVIEWER = Symbol("reviewer");

export function provideReviewer(reviewer: Reviewer): void {
	setContext(REVIEWER, reviewer);
}

/**
 * Provides the reviewer by the name `repository` signs its commits with. A
 * repository with no name set, or whose name could not be read, leaves the
 * person glyph, which is all the initials would replace.
 *
 * Call during component initialisation.
 */
export function provideSigningReviewer(repository: string): void {
	let name = $state<string | null>(null);
	void safeInvoke<string | null>("get_user_name", { path: repository })
		.then((signing) => {
			name = signing ?? null;
		})
		.catch(() => {
			name = null;
		});
	provideReviewer({
		get initials() {
			return name === null ? null : initials(name);
		},
	});
}

export function reviewer(): Reviewer | undefined {
	return getContext<Reviewer | undefined>(REVIEWER);
}

export function initials(name: string): string | null {
	const words = name.trim().split(/\s+/).filter(Boolean);
	if (words.length === 0) return null;
	const first = [...words[0]][0];
	const last = words.length > 1 ? [...words[words.length - 1]][0] : "";
	return (first + last).toUpperCase();
}
