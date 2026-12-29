import abbreviations from "./abbreviations.json" with { type: "json" };
import type { CodeFile } from "./code-files.js";
import { type DeclaredName, declaredNames } from "./declared-names.js";

/** The lines a one-letter name may live, as `i` does in a short loop. */
const SHORT_LIFE = 3;

/** A place on a screen or in a grid, and a value nothing reads. */
const KNOWN_LETTERS = ["x", "y", "_"];

/** The second is the name of one that nothing reads. */
const CAUGHT = ["error", "_error"];

const WHOLE_WORDS = new Map(Object.entries(abbreviations));

export function unclearNames(files: readonly CodeFile[]): string[] {
	const unclear = files.flatMap((file) =>
		declaredNames(file)
			.flatMap(whyUnclear)
			.map((why) => `${file.path}: ${why}`),
	);

	return Array.from(new Set(unclear));
}

function whyUnclear({ name, lines, isCaught }: DeclaredName): string[] {
	if (isCaught && !CAUGHT.includes(name)) {
		return [`${name}, call what is caught error`];
	}

	const short = wordsOf(name).filter((word) => WHOLE_WORDS.has(word));
	const outlives =
		name.length === 1 && lines > SHORT_LIFE && !KNOWN_LETTERS.includes(name);

	return [
		...short.map(
			(word) => `${name}, write ${WHOLE_WORDS.get(word)} for ${word}`,
		),
		...(outlives ? [`${name}, lives longer than ${SHORT_LIFE} lines`] : []),
	];
}

function wordsOf(name: string): string[] {
	const words = name.match(/[A-Z]+(?![a-z])|[A-Z]?[a-z]+/g) ?? [];

	return words.map((word) => word.toLowerCase());
}
