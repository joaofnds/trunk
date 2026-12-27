import { lineAt } from "../../../../scripts/source-text.js";
import { WordedSource, wordingsIn } from "./wordings.js";

const ODD = [
	/\b(?:failed to|unable to|couldn['’]t)\b/i,
	/^\s*(?:click to )?try again\W*$/i,
	/\S\.\.\.(?!\S)/,
	/\bcan['’]t be undone\b/,
];

const RUST_STRING = /"(?:[^"\\]|\\[\s\S])*"/g;

/** Every string that opens a failure with other words than "Could not", names a
 *  retry anything else, spells an ellipsis with three dots, or warns that an action
 *  is final in other words than "cannot be undone". */
export function oddWordings(
	path: string,
	{ source }: { readonly source: string },
): string[] {
	const file = new WordedSource(path, { source });

	return file.quoted(wordingsIn(file.ast).filter(({ text }) => isOdd(text)));
}

export function oddRustWordings(source: string): string[] {
	return Array.from(source.matchAll(RUST_STRING))
		.filter(({ 0: quoted }) => isOdd(quoted.slice(1, -1)))
		.map(
			({ 0: quoted, index }) => `${quoted} at line ${lineAt(source, index)}`,
		);
}

function isOdd(text: string): boolean {
	return ODD.some((odd) => odd.test(text));
}
