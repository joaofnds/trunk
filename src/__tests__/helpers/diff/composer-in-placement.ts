import { createRawSnippet } from "svelte";
import type {
	ComposerPlacement,
	DiffComposer,
} from "../../../lib/review/composer-place.js";

const card = createRawSnippet<[ComposerPlacement]>((placement) => ({
	render: () => `<p>the composer card in the ${placement()}</p>`,
}));

export function composerAt(line: number): DiffComposer {
	return {
		place: {
			path: "README.md",
			side: "New",
			startLine: line,
			endLine: line,
			wholeFile: false,
		},
		card,
	};
}
