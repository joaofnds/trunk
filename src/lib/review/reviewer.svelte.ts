// The person at the keyboard, as the review draws them beside their comments.
// The repo view provides it from the repository's `user.name`, so a card or a
// reply anywhere under it shows the same face without being handed it.

import { getContext, setContext } from "svelte";
import { initials } from "../initials.js";
import { safeInvoke } from "../invoke.js";

interface Reviewer {
	/** Empty while the name is unknown or unset. */
	readonly initials: string;
}

/** The context key, exported for a test that renders under a known reviewer. */
export const REVIEWER = Symbol("reviewer");

/**
 * Provides the reviewer by the name `repository` signs its commits with. A
 * repository with no name set, or whose name could not be read, leaves the
 * person glyph, which is all the initials would replace.
 *
 * Call during component initialisation.
 */
export function provideSigningReviewer(repository: string): void {
	let name = $state("");
	void safeInvoke("get_user_name", { path: repository })
		.then((signing) => {
			name = signing ?? "";
		})
		.catch(() => {
			name = "";
		});
	setContext<Reviewer>(REVIEWER, {
		get initials() {
			return initials(name);
		},
	});
}

export function reviewer(): Reviewer | undefined {
	return getContext<Reviewer | undefined>(REVIEWER);
}
