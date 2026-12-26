import type { Detection } from "../../../lib/command-arguments.js";
import type { CreditRun, LineCredits } from "../../../lib/command-replies.js";
import { pathKey } from "../../../lib/files/file-status.js";
import type { ShownLines } from "../../../lib/files/shown-file.js";
import {
	type BlameOptions,
	type Credits,
	GitLineAuthors,
	type LastChange,
	type LineAuthor,
} from "../../../lib/history/line-author.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";

export const AUTHORED = "5eed000000000000000000000000000000000000";

export const PARENT = "decade0000000000000000000000000000000000";

const AT_SHOWN = { type: "commit", oid: SHOWN } as const;

export const PLAIN: Detection = {
	ignoreWhitespace: false,
	moves: false,
	copies: false,
};

const GIT_OPTIONS: BlameOptions = { ignoreLists: "applied", detection: PLAIN };

export const SPAN: ShownLines = {
	side: AT_SHOWN,
	path: pathKey("src/backoff.ts"),
	lines: { first: 12, last: 12 },
	shownId: null,
	ignoreWhitespace: false,
};

export const CHANGED_LINE = {
	line: 12,
	count: 1,
	kind: "committed",
	commit: AUTHORED,
	source_path: "src/retry.ts",
	source_line: 9,
	credit: "changed",
} as const satisfies CreditRun;

export const EDITED_LINE = {
	...CHANGED_LINE,
	before: { commit: PARENT, path: "src/retry.ts" },
} satisfies CreditRun;

export function creditsOfOneLine(run: CreditRun = EDITED_LINE): LineCredits {
	return {
		status: "credited",
		runs: [run],
		commits: {
			[AUTHORED]: {
				summary: "Back off before retrying",
				author_name: "Ana Lima",
				author_email: "ana@example.com",
				author_timestamp: 1_765_000_000,
				committer_name: "Bo Chen",
				committer_email: "bo@example.com",
				committer_timestamp: 1_765_100_000,
				boundary: false,
			},
		},
	};
}

export function onlyChange(credits: Credits): LastChange {
	if (credits.status !== "credited") throw new Error("refused");

	const [change] = credits.changes;
	if (change === undefined) throw new Error("no line credited");

	return change;
}

export function creditsOfSpan(span: ShownLines = SPAN): Promise<Credits> {
	return new GitLineAuthors("/repo", () => GIT_OPTIONS).creditsOf(span);
}

export const commitDetails = (summary: string, name: string) => ({
	summary,
	author_name: name,
	author_email: "dev@example.com",
	author_timestamp: 1_765_000_000,
	committer_name: name,
	committer_email: "dev@example.com",
	committer_timestamp: 1_765_000_000,
	boundary: false,
});

export function anAuthor(overrides: Partial<LineAuthor> = {}): LineAuthor {
	return {
		commit: AUTHORED,
		summary: "Back off before retrying",
		name: "Ana Lima",
		time: 1_765_000_000,
		sourcePath: pathKey("src/retry.ts"),
		sourceLine: 9,
		credit: "changed",
		boundary: false,
		before: null,
		...overrides,
	};
}
