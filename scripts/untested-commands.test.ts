import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { repositoryFiles } from "./repository-files.js";

/** Its default replies name a command without testing it. */
const DEFAULT_REPLIES = "src/__tests__/helpers/empty-repository.ts";

/** Each is sent to the real backend in the suite named, which reads what it did. */
const SEEN_BY_EFFECT = new Map([
	["ensure_review_snapshot", "tests/app/uncommitted-comment.test.ts"],
	["resolve_commit_hashes", "tests/app/review-commit-links.test.ts"],
]);

it("each command the window can send is named in a test", () => {
	const [, replies] = readFileSync("src/lib/command-replies.ts", "utf8").split(
		"export interface CommandReplies {",
	);
	const commands = Array.from(replies.matchAll(/^\treadonly (\w+): /gm)).map(
		([, command]) => command,
	);
	const tests = repositoryFiles()
		.filter((path) => /\.test\.ts$|^src\/__tests__\/|^tests\//.test(path))
		.filter((path) => path !== DEFAULT_REPLIES)
		.filter((path) => path.endsWith(".ts"))
		.map((path) => readFileSync(path, "utf8"))
		.join("\n");

	const unnamed = commands.filter(
		(command) =>
			!tests.includes(`"${command}"`) && !SEEN_BY_EFFECT.has(command),
	);

	expect(commands.length).toBeGreaterThan(0);
	expect(unnamed).toEqual([]);
});
