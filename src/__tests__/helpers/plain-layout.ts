import type { ShownAuthors } from "../../lib/diff/diff-layout.svelte.js";

export const noAuthors: ShownAuthors = {
	credit: null,
	blame: null,
	open: () => {},
	openBefore: undefined,
};

/** What a layout of a diff's source is given while no comment, search, credit
 *  or blame is on show. */
export const plainLayout = {
	activeMatch: null,
	composer: null,
	startAt: null,
	authors: noAuthors,
};
