/** Counts what the codebase is getting rid of, per file, and fails when a file's
 *  count differs from the one `scripts/ratchet.json` records. A count that rose is
 *  a new case, and one that fell has to be recorded or the next case would fit. */
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { isShippedCode, isSource, isTestCode } from "./file-kinds.js";
import { fiftiesPastLimit } from "./long-files.js";
import { repositoryFiles } from "./repository-files.js";
import { blanked, commentsIn } from "./source-text.js";

type Counts = Record<string, number>;

interface Rule {
	readonly name: string;
	readonly why: string;
	covers(path: string): boolean;
	count(source: string): number;
}

/** The rules' own test, whose samples hold what each rule counts. */
const SAMPLES = "scripts/ratchet.test.ts";

const RULES: readonly Rule[] = [
	{
		name: "module-mocks",
		why: "A test that replaces a module keeps passing after that module changes. Run on RepositoryReadHost instead, which fakes only what is behind Tauri.",
		covers: (path) => /^(src|tests|scripts)\/.*\.ts$/.test(path),
		count: moduleMocksIn,
	},
	{
		name: "mock-functions",
		why: "A mocked callback says that it was called and not what else happened, and one with an answer stands in for code of ours. Hand in a callback that records what it was given, as the helpers in src/__tests__/helpers do, or a Fake where the callback keeps state. For what the browser answers, replaceUntilTestEnds puts a function of yours in its place.",
		covers: isTestCode,
		count: mockFunctionsIn,
	},
	{
		name: "comment-citations",
		why: "A comment that cites a card, a decision, a milestone or a document by number, a /tmp or .boris path or a line number sends its reader to something they cannot open or that has moved. Say what the citation would have told them.",
		covers: isSource,
		count: citationsIn,
	},
	{
		name: "em-dashes",
		why: "An em dash in a comment hides how its two halves relate. Write the relation out, with since, so, which or a new sentence.",
		covers: isSource,
		count: emDashesIn,
	},
	{
		name: "guessed-waits",
		why: "A test that waits one promise step or a fixed time breaks when the code takes one more step or the machine is slower. Wait on what it shows with waitFor, on repliesShown for the replies already on their way, or on setImmediate outside a component.",
		covers: isTestCode,
		count: guessedWaitsIn,
	},
	{
		name: "joined-absences",
		why: "toHaveClass under not passes as long as one of the classes is missing, so the others can appear unseen. Deny one class in each assertion.",
		covers: isTestCode,
		count: joinedAbsencesIn,
	},
	{
		name: "class-lookups",
		why: "Code that finds an element by a class breaks when that class is renamed or becomes a utility, though nothing it asks about changed. Look by role and name, by a data attribute the markup carries for it, or ask the component that owns the element. The selectors shared by the suites are in src/__tests__/helpers/diff-parts.ts and its neighbors.",
		covers: (path) => /^(?:src|tests)\/.*\.(?:ts|svelte)$/.test(path),
		count: classLookupsIn,
	},
	{
		name: "test-file-helpers",
		why: "A helper or a Fake declared in a test file hides its tests and is copied by the next file that needs it. Give it a file of its own in its feature's folder of src/__tests__/helpers, in tests/app/harness or tests/visual, or beside a script's test.",
		covers: (path) => /^(?:src|tests|scripts)\/.*\.test\.ts$/.test(path),
		count: helpersIn,
	},
	{
		name: "rust-test-file-helpers",
		why: "A helper function, a type or a macro declared among Rust tests hides them and is copied by the next file that needs it. Give it a file named after what it speaks of: beside the test file that reads it, as tests/shallow_clones.rs is to tests.rs, or in the crate's shared test utilities where several features read it.",
		covers: (path) => /^src-tauri\/.*\.rs$/.test(path),
		count: rustHelpersIn,
	},
	{
		name: "not-open-errors",
		why: "The user reads one sentence for a repository that is not open, whatever found it closed. Return RepoPath::not_open.",
		covers: (path) =>
			/^src-tauri\/.*\.rs$/.test(path) && path !== "src-tauri/src/repo_path.rs",
		count: notOpenErrorsIn,
	},
	{
		name: "inline-rust-tests",
		why: "Tests written inside the file they test open with it every time. Declare #[cfg(test)] mod tests; at its end and move them to a file beside it.",
		covers: (path) => /^src-tauri\/.*\.rs$/.test(path),
		count: inlineTestsIn,
	},
	{
		name: "long-files",
		why: "A file holds one concept, and past 300 lines it usually holds a second. Each 50 lines more count as one. Move the second concept to a file named after it. Raise the count only when the file has no second concept, and say so in the commit.",
		covers: isShippedCode,
		count: fiftiesPastLimit,
	},
];

const MODULE_MOCK = /\bvi\s*\.\s*(?:doMock|mock)\(/g;
const MOCK_FUNCTION = /\bvi\s*\.\s*(?:fn|spyOn)\b/g;
const CITATIONS =
	/\bTRUNK-\d+|\bD\d+\b|\bmilestone \d+|(?<![\w/])\/tmp\/|\b[\w-]+\.(?:rs|ts|svelte|css|md):\d+|\bdoc-\d+|\.boris\//g;
const EM_DASH = /\u2014/g;
const INLINE_TESTS = /^#\[cfg\(test\)\]\n(?:#\[.*\]\n)*mod \w+ \{/gm;
const GUESSED_WAIT =
	/\bawait\s+Promise\.resolve\(\)|\bnew Promise(?:<\w+>)?\(\s*\((\w+)\)\s*=>\s*setTimeout\(\1(?:,\s*[\d_]+)?\)/g;
const JOINED_ABSENCE =
	/\.not\s*\.toHaveClass\(\s*(?:"[^"]*\s[^"]*"|[^),]+,\s*[^)\s])/g;
/** A class named by a selector, handed to a lookup or held in a constant. The
 *  ones the backend writes into highlighted code and rendered Markdown, and the
 *  one that marks such a document, are a contract, so they do not count. */
const CLASS_LOOKUP =
	/(?:\b(?:querySelector(?:All)?|closest|matches|locator|textsOf)(?:<[\w<>[\]]+>)?\(\s*(?:[\w.]+(?:\(\))?,\s*)?|^(?:export )?const [A-Z_]+ =\s*)(["'`])(?:(?!\1).)*?(?<![\w)\]}./])\.(?!md-|syn-|lucide-|markdown-body|rendered-fold-note|[\w-]+\()[a-z]/gm;
const HELPER = /^\s*(?:async )?function\*? \w+|^\s*(?:abstract )?class \w+/gm;
const ARROW_FUNCTION =
	/^(\t*)const \w+(?:: [^=\n]+)? = (?:async )?(?:<[^>\n]+>)?(?:\([^)]*\)(?:: [^=\n]+)?|\w+) =>/gm;
const RUST_COMMENT_OR_LITERAL =
	/\/\/[^\n]*|\/\*[\s\S]*?\*\/|\br(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"|'(?:\\[^']+|[^'\\])'/g;
/** An error's code comes first and its message after it. */
const NOT_OPEN_ERROR = /\bCode::NotOpen,(?!\s*\))/g;
const RUST_TEST = /^( *)#\[(?:\w+::)*test\b/gm;
/** A macro handed a list of named cases, which makes a test of each. */
const RUST_CASES = /^( *)\w+! \{\s*[a-z]+_\w+(?::| =>)\s/gm;
const RUST_ITEM =
	/^( *)(?:pub(?:\([^)]*\))? )?(?:(?:const |async |unsafe )*fn|struct|enum|union|trait|type|macro_rules|(?:unsafe )?impl)\b/gm;

export function moduleMocksIn(source: string): number {
	return source.match(MODULE_MOCK)?.length ?? 0;
}

export function mockFunctionsIn(source: string): number {
	return source.match(MOCK_FUNCTION)?.length ?? 0;
}

export function citationsIn(source: string): number {
	return countInComments(source, CITATIONS);
}

export function emDashesIn(source: string): number {
	return countInComments(source, EM_DASH);
}

function countInComments(source: string, pattern: RegExp): number {
	return commentsIn(source).flatMap((comment) => comment.match(pattern) ?? [])
		.length;
}

export function guessedWaitsIn(source: string): number {
	return source.match(GUESSED_WAIT)?.length ?? 0;
}

export function joinedAbsencesIn(source: string): number {
	return source.match(JOINED_ABSENCE)?.length ?? 0;
}

export function classLookupsIn(source: string): number {
	return source.match(CLASS_LOOKUP)?.length ?? 0;
}

export function helpersIn(source: string): number {
	const named = source.match(HELPER)?.length ?? 0;
	const arrows = Array.from(source.matchAll(ARROW_FUNCTION)).filter(
		({ index, 1: indentation = "" }) =>
			indentation === "" ||
			opensDescribe(source.slice(0, index), indentation.length),
	);

	return named + arrows.length;
}

/** Biome indents each block by one tab. */
function opensDescribe(before: string, depth: number): boolean {
	const opening = before
		.split("\n")
		.findLast((line) => line.trim() !== "" && line.search(/[^\t]/) < depth);

	return opening?.trimStart().startsWith("describe") ?? false;
}

/** What a file of Rust tests declares besides them. What one test declares inside
 *  itself stays with it, and so does a file that holds no test. */
export function inlineTestsIn(source: string): number {
	return source.match(INLINE_TESTS)?.length ?? 0;
}

export function rustHelpersIn(source: string): number {
	const code = source.replace(RUST_COMMENT_OR_LITERAL, blanked);
	const tests = countInModules(code, RUST_TEST);
	if (tests === 0 && countInModules(code, RUST_CASES) === 0) return 0;

	return countInModules(code, RUST_ITEM) - tests;
}

/** How often `pattern`, which captures the indentation, matches outside every
 *  block but a module's. A module named by a macro's argument belongs to that macro.
 *  rustfmt indents each block by four spaces. */
function countInModules(code: string, pattern: RegExp): number {
	return Array.from(code.matchAll(pattern)).filter(
		({ index, 1: indentation = "" }) =>
			indentation === "" ||
			/^ *(?:pub(?:\([^)]*\))? )?mod \w/.test(
				openingOf(code.slice(0, index), indentation.length),
			),
	).length;
}

function openingOf(before: string, depth: number): string {
	return (
		before
			.split("\n")
			.findLast((line) => line.trim() !== "" && line.search(/[^ ]/) < depth) ??
		""
	);
}

export function notOpenErrorsIn(source: string): number {
	return source.match(NOT_OPEN_ERROR)?.length ?? 0;
}

export function breaches(held: Counts, recorded: Counts): string[] {
	const paths = Array.from(
		new Set([...Object.keys(held), ...Object.keys(recorded)]),
	);

	return paths.sort().flatMap((path) => {
		const now = held[path] ?? 0;
		const allowed = recorded[path] ?? 0;
		if (now > allowed) {
			return `${path} holds ${now}, and only ${allowed} are recorded. Take the new one out.`;
		}

		if (now === allowed) return [];

		const remedy =
			now === 0
				? "Take it out of scripts/ratchet.json."
				: `Lower its count in scripts/ratchet.json to ${now}.`;

		return `${path} holds ${now}, and ${allowed} are recorded. ${remedy}`;
	});
}

function countHeld(rule: Rule, paths: readonly string[]): Counts {
	const held: Counts = {};
	for (const path of paths) {
		if (!rule.covers(path)) continue;

		const count = rule.count(readFileSync(path, "utf8"));
		if (count > 0) held[path] = count;
	}

	return held;
}

function main(): void {
	const recorded: Record<string, Counts> = JSON.parse(
		readFileSync("scripts/ratchet.json", "utf8"),
	);
	const paths = repositoryFiles().filter((path) => path !== SAMPLES);
	let failed = false;
	for (const rule of RULES) {
		const found = breaches(countHeld(rule, paths), recorded[rule.name] ?? {});
		if (found.length === 0) continue;

		failed = true;
		console.error(`${rule.name}: ${rule.why}\n  ${found.join("\n  ")}\n`);
	}

	if (failed) process.exit(1);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
