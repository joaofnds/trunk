import { createRawSnippet } from "svelte";
import type { DiffComposer } from "../../lib/review/composer-place.js";
import { PATH } from "./diff-row-fixture.js";

export const COMPOSER_TEXT = "the composer card";

const card = createRawSnippet(() => ({
	render: () => `<p>${COMPOSER_TEXT}</p>`,
}));

/** A composer for a comment on the new file's `line`, open between the rows. */
export function composerOn(line: number): DiffComposer {
	return {
		place: {
			path: PATH,
			side: "New",
			startLine: line,
			endLine: line,
			wholeFile: false,
		},
		card,
	};
}
