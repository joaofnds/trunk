/** Holds the TypeScript to the rules of its style that only a parser can check,
 *  and the whole code to its share of comments. One program reads and parses each
 *  file once for all of them, since a test for each took twenty seconds on a
 *  busy runner. */
import { readFileSync } from "node:fs";
import { bareFlags } from "./bare-flags.js";
import { branchingTests } from "./branching-tests.js";
import { type CodeFile, codeFile } from "./code-files.js";
import { crowdedAreas } from "./crowded-areas.js";
import { isSource } from "./file-kinds.js";
import { filesOfAKind } from "./files-of-a-kind.js";
import { hedgedTitles } from "./hedged-titles.js";
import { keywordPrivates } from "./keyword-privates.js";
import { misusedSteps } from "./misused-steps.js";
import { crowdedStatements, unbrokenBodies } from "./paragraph-breaks.js";
import { quotedSubjects } from "./quoted-subjects.js";
import { repositoryFiles } from "./repository-files.js";
import { unclearNames } from "./unclear-names.js";
import { unnamedNumbers } from "./unnamed-numbers.js";
import { unnamedSubjects } from "./unnamed-subjects.js";

interface Rule {
	readonly why: string;
	broken(files: readonly CodeFile[]): string[];
}

/** Lines of comment in a thousand lines. A limit is only ever lowered. */
const COMMENT_LIMITS = {
	scripts: 18,
	src: 16,
	"src/__tests__": 15,
	"src/components": 6,
	"src/lib": 19,
	"src-tauri/fixtures": 18,
	"src-tauri/git": 22,
	"src-tauri/review": 25,
	"src-tauri/src": 25,
	"src-tauri/tests": 9,
	"src-tauri/tui": 11,
	"src-tauri/update-release": 5,
	"src-tauri/watch": 23,
	tests: 17,
};

const paths = repositoryFiles();
const sources = new Map(
	paths.filter(isSource).map((path) => [path, readFileSync(path, "utf8")]),
);

const RULES: readonly Rule[] = [
	{
		why: "Write a name in whole words, and give one that lives past a few lines more than a letter. What is caught is an error.",
		broken: unclearNames,
	},
	{
		why: "A bare true or false tells its reader nothing. Give the function one name for each choice, or take a field that says what it is.",
		broken: bareFlags,
	},
	{
		why: "A chain transforms values and a loop takes the effects. Keep one that changes something in a for loop.",
		broken: misusedSteps,
	},
	{
		why: "A private member is written with a hash. The word private stays on what a constructor is handed.",
		broken: keywordPrivates,
	},
	{
		why: "A bare number does not say what it counts or where it comes from. Give it a constant, a field or a place in a list.",
		broken: unnamedNumbers,
	},
	{
		why: "An empty line follows each early return and stands above each result.",
		broken: crowdedStatements,
	},
	{
		why: "These bodies name values and act on them in one block. Part their steps with an empty line, and where no step ends, find what the function is for.",
		broken: unbrokenBodies,
	},
	{
		why: "A branch in a test is a second test, and a loop over rows is it.each.",
		broken: (files) => branchingTests(files.filter(isUnitTest)),
	},
	{
		why: "A group takes the function or the component it tests and not its quoted name, so that a rename carries the title along.",
		broken: (files) => quotedSubjects(files.filter(isUnitTest)),
	},
	{
		why: "A test file opens on what it tests, in a group that takes the component itself where one lies beside it.",
		broken: (files) =>
			unnamedSubjects(
				files.filter(isUnitTest).filter(({ path }) => path.startsWith("src/")),
				new Set(paths),
			),
	},
	{
		why: "A test's name says what happens, in the present: no should, no full stop, and more than that it works.",
		broken: (files) => hedgedTitles(files.filter(isUnitTest)),
	},
	{
		why: "A file named by the kind of thing in it gathers what has nothing in common, and each change to one concept then edits it. Name it after the concept.",
		broken: () => filesOfAKind(paths),
	},
	{
		why: "These areas hold more comments than they may. A comment stays where the code would be misread or silently broken without it. A clearer name, a smaller function or a page under docs/ takes the place of any other.",
		broken: () => crowdedAreas(sources, COMMENT_LIMITS),
	},
];

function isUnitTest({ path }: CodeFile): boolean {
	return path.endsWith(".test.ts");
}

const code = Array.from(sources)
	.filter(([path]) =>
		/^(?:[^/]*|(?:src|scripts|tests)\/.*)\.(?:ts|svelte)$/.test(path),
	)
	.map(([path, source]) => codeFile(path, { source }));
const refusals = RULES.flatMap(({ why, broken }) => {
	const found = broken(code);

	return found.length === 0 ? [] : [`${why}\n  ${found.join("\n  ")}\n`];
});
if (refusals.length > 0) {
	console.error(refusals.join("\n"));
	process.exit(1);
}
