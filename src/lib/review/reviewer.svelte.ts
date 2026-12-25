import { getContext, setContext } from "svelte";
import { initials } from "../initials.js";
import { safeInvoke } from "../invoke.js";

interface Reviewer {
	/** Empty while the name is unknown or unset. */
	readonly initials: string;
}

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
