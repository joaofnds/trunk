/** Counts what the codebase is getting rid of, per file, and fails when a file's
 *  count differs from the one `scripts/ratchet.json` records. A count that rose is
 *  a new case, and one that fell has to be recorded or the next case would fit. */
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

type Counts = Record<string, number>;

interface Rule {
	readonly name: string;
	readonly why: string;
	covers(path: string): boolean;
	count(source: string): number;
}

const RULES: readonly Rule[] = [
	{
		name: "module-mocks",
		why: "A test that replaces a module keeps passing after that module changes. Run on RepositoryReadHost instead, which fakes only what is behind Tauri.",
		covers: (path) =>
			/^(src|tests|scripts)\/.*\.ts$/.test(path) &&
			path !== "scripts/ratchet.test.ts",
		count: moduleMocksIn,
	},
	{
		name: "mock-functions",
		why: "A mocked callback says that it was called and not what else happened, and one with an answer stands in for code of ours. Hand in a callback that records what it was given, as the helpers in src/__tests__/helpers do, or a Fake where the callback keeps state.",
		covers: isTestCode,
		count: mockFunctionsIn,
	},
	{
		name: "comment-citations",
		why: "A comment that cites a card, a decision or a milestone by number, a /tmp path or a line number sends its reader to something they cannot open or that has moved. Say what the citation would have told them.",
		covers: isProduction,
		count: citationsIn,
	},
	{
		name: "clock-reads",
		why: "Code that reads the clock or sleeps makes its test wait in real time. Take the time as an argument, or wait on a channel with a deadline. The watch and terminal crates refuse both through clippy.",
		covers: (path) =>
			isProduction(path) && /^src-tauri\/(?:(?:git|review)\/)?src\//.test(path),
		count: clockReadsIn,
	},
	{
		name: "guessed-waits",
		why: "A test that waits one promise step or a fixed time breaks when the code takes one more step or the machine is slower. Wait on what it shows with waitFor, on repliesShown for the replies already on their way, or on setImmediate outside a component.",
		covers: isTestCode,
		count: guessedWaitsIn,
	},
	{
		name: "test-file-helpers",
		why: "A helper or a Fake declared in a test file hides its tests and is copied by the next file that needs it. Give it a file of its own in src/__tests__/helpers, tests/app/harness or tests/visual.",
		covers: (path) => /^(?:src|tests)\/.*\.test\.ts$/.test(path),
		count: helpersIn,
	},
];

const MODULE_MOCK = /\bvi\s*\.\s*(?:doMock|mock)\(/g;
const MOCK_FUNCTION = /\bvi\s*\.\s*fn\b/g;
const COMMENTS = /<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(?<!:)\/\/.*/g;
const CITATIONS =
	/\bTRUNK-\d+|\bD\d+\b|\bmilestone \d+|(?<![\w/])\/tmp\/|\b[\w-]+\.(?:rs|ts|svelte|css|md):\d+/g;
const CLOCK_READ = /\b(?:Instant::now|SystemTime::now|thread::sleep)\b/g;
const GUESSED_WAIT =
	/\bawait\s+Promise\.resolve\(\)|\bnew Promise(?:<\w+>)?\(\s*\((\w+)\)\s*=>\s*setTimeout\(\1(?:,\s*[\d_]+)?\)/g;
const HELPER =
	/^\s*(?:async )?function\*? \w+|^\s*(?:abstract )?class \w+|^const \w+(?:: [^=\n]+)? = (?:async )?(?:<[^>\n]+>)?(?:\([^)]*\)(?:: [^=\n]+)?|\w+) =>/gm;
const RUST_UNIT_TESTS = /#\[cfg\(test\)\]\s*mod tests \{[\s\S]*/;

export function moduleMocksIn(source: string): number {
	return source.match(MODULE_MOCK)?.length ?? 0;
}

export function mockFunctionsIn(source: string): number {
	return source.match(MOCK_FUNCTION)?.length ?? 0;
}

export function citationsIn(source: string): number {
	const comments = source.replace(RUST_UNIT_TESTS, "").match(COMMENTS) ?? [];

	return comments.flatMap((comment) => comment.match(CITATIONS) ?? []).length;
}

export function clockReadsIn(source: string): number {
	return source.replace(RUST_UNIT_TESTS, "").match(CLOCK_READ)?.length ?? 0;
}

export function guessedWaitsIn(source: string): number {
	return source.match(GUESSED_WAIT)?.length ?? 0;
}

export function helpersIn(source: string): number {
	return source.match(HELPER)?.length ?? 0;
}

export function isTestCode(path: string): boolean {
	return /^(?:src\/.*(?:\.test\.ts$|__tests__\/.*\.ts$)|tests\/.*\.ts$)/.test(
		path,
	);
}

export function isProduction(path: string): boolean {
	return (
		/^(src|src-tauri\/(?:[\w-]+\/)?src)\/.*\.(rs|ts|svelte)$/.test(path) &&
		!/\.test\.ts$|\/__tests__\/|\/tests?\.rs$|\/tests\//.test(path)
	);
}

export function breaches(held: Counts, recorded: Counts): string[] {
	const paths = [...new Set([...Object.keys(held), ...Object.keys(recorded)])];

	return paths.sort().flatMap((path) => {
		const now = held[path] ?? 0;
		const allowed = recorded[path] ?? 0;
		if (now > allowed)
			return `${path} holds ${now}, and only ${allowed} are recorded. Take the new one out.`;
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

function sourcesInRepository(): string[] {
	const listed = execFileSync(
		"git",
		["ls-files", "--cached", "--others", "--exclude-standard"],
		{ encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
	);

	return listed.split("\n").filter((path) => path !== "" && existsSync(path));
}

function main(): void {
	const recorded: Record<string, Counts> = JSON.parse(
		readFileSync("scripts/ratchet.json", "utf8"),
	);
	const paths = sourcesInRepository();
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
