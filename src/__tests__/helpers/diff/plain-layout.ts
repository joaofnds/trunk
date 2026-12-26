import type { ShownAuthors } from "../../../lib/diff/diff-layout.svelte.js";

export const noAuthors: ShownAuthors = {
	credit: null,
	blame: null,
	open: () => {},
	openBefore: () => {},
};

export const plainLayout = {
	activeMatch: null,
	composer: null,
	startAt: null,
	authors: noAuthors,
};
