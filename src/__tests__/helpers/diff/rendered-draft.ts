import { createRawSnippet } from "svelte";
import type { DiffComposer } from "../../../lib/review/composer-place.js";

const card = createRawSnippet<Parameters<DiffComposer["card"]>>(
	(placement) => ({ render: () => `<div>Draft in ${placement()}</div>` }),
);

const footer = createRawSnippet<[DiffComposer["card"]]>(() => ({
	render: () => "<div>Draft in footer</div>",
}));

export function draftOnDocument(
	side: "Old" | "New",
	startLine: number,
	endLine: number,
) {
	const place = { path: "README.md", side, startLine, endLine } as const;

	return { place: { ...place, wholeFile: false }, card, footer };
}
