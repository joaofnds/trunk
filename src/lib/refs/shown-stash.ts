const BRANCH_GIT_WROTE = /^On (?:\(no branch\)|\S+): (?=\S)/;

/** Git calls a stash the user named "On main: their words", and one they did not
 *  "WIP on main: the commit". */
export function shownStash(name: string): string {
	return name.replace(BRANCH_GIT_WROTE, "");
}
