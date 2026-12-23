import type { FileAtCommit } from "../../lib/file-history.js";
import { FileHistoryVisit } from "../../lib/file-history-visit.svelte.js";
import type { LineAuthor } from "../../lib/line-author.js";
import type { ShownFile } from "../../lib/shown-file.js";
import {
	aChangedFile,
	aFileChange,
	FakeFileHistories,
} from "./fake-file-histories.js";

export const TIP = "c0ffee0000000000000000000000000000000000";
export const RETRY = { commit: TIP, path: "src/retry.ts" };
export const NEWEST = aFileChange(TIP);
export const MIDDLE = aFileChange("5eed000000000000000000000000000000000000");
export const OLDEST = aFileChange("decade0000000000000000000000000000000000", {
	change: { kind: "added" },
});
export const EARLIER = { commit: MIDDLE.commit, path: "src/retry.ts" };

export function creditTo(
	change: { commit: string; path: string },
	line: number,
	before: FileAtCommit | null = null,
): LineAuthor {
	return {
		commit: change.commit,
		summary: "Back off before retrying",
		name: "Ana Lima",
		time: 1_765_000_000,
		sourcePath: change.path,
		sourceLine: line,
		credit: "changed",
		boundary: false,
		before,
	};
}

export const BACKOFF = { commit: TIP, path: "src/backoff.ts" };
export const RENAME = aFileChange(TIP, {
	path: "src/backoff.ts",
	change: { kind: "renamed", oldPath: "src/retry.ts", edited: false },
});

export const IMPLEMENTATION = aChangedFile("src/retry.ts");
export const TEST = aChangedFile("src/retry.test.ts");
export const NOTES = aChangedFile("docs/retry.md", "Added");
export const FILES_AT_TIP = [NOTES, IMPLEMENTATION, TEST];
export const FILES_EARLIER = [IMPLEMENTATION];

export const RETRY_TEST = { commit: TIP, path: "src/retry.test.ts" };
export const TEST_NEWEST = aFileChange(TIP, { path: "src/retry.test.ts" });
export const TEST_ADDED = aFileChange(
	"feed000000000000000000000000000000000000",
	{
		path: "src/retry.test.ts",
		change: { kind: "added" },
	},
);

export const RETRY_LINES = { ...RETRY, lines: { first: 12, last: 13 } };
export const LINES_WRITTEN = aFileChange(TIP, {
	lines: [
		{ number: 12, text: "const base = 100;", written: false },
		{ number: 13, text: "const max = 2500;", written: true },
	],
});
export const LINES_CUT = aFileChange(MIDDLE.commit, {
	lines: [
		{ number: 14, text: "const base = 100;", written: false },
		{ number: 15, text: "const max = 1500;", written: false },
	],
});
export const LINES_JOINED = aFileChange(OLDEST.commit, { lines: [] });

export const NOTHING_TO_REOPEN = () => Promise.resolve();
export const COMMIT_DIFF = "retry.ts in c0ffee0";
export const SHOWN_AT_TIP: ShownFile = {
	side: { type: "commit", oid: TIP },
	path: "src/retry.ts",
};

/** The histories of src/retry.ts and its test, which three commits wrote. */
export function retryHistories(): FakeFileHistories {
	const histories = new FakeFileHistories();
	histories.seed(RETRY, [NEWEST, MIDDLE, OLDEST]);
	histories.seed(BACKOFF, [RENAME]);
	histories.seed(RETRY_TEST, [TEST_NEWEST, TEST_ADDED]);
	histories.seedFiles(TIP, FILES_AT_TIP);
	histories.seedFiles(MIDDLE.commit, FILES_EARLIER);
	histories.seedStarts(SHOWN_AT_TIP, [{ ...RETRY, change: TIP }]);
	histories.seedStarts({ ...SHOWN_AT_TIP, path: RETRY_TEST.path }, [
		{ ...RETRY_TEST, change: TIP },
	]);
	histories.seed(RETRY_LINES, [LINES_WRITTEN, LINES_CUT, LINES_JOINED]);
	return histories;
}

/** A visit over a window that shows the diff named `diff`. */
export function visitFrom(
	histories: FakeFileHistories,
	diff: string | null,
): FileHistoryVisit {
	return new FileHistoryVisit({ histories, diff: () => diff });
}
