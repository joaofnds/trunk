import { pathKey } from "../../../lib/files/file-status.js";
import type { ShownFile } from "../../../lib/files/shown-file.js";
import type { FileAtCommit } from "../../../lib/history/file-history.js";
import { FileHistoryVisit } from "../../../lib/history/file-history-visit.svelte.js";
import type { LineAuthor } from "../../../lib/history/line-author.js";
import { makeFile } from "../factories.js";
import { aFileChange, FakeFileHistories } from "./fake-file-histories.js";
import { pressTo } from "./press-to.js";

export const TIP = "c0ffee0000000000000000000000000000000000";
export const RETRY = { commit: TIP, path: pathKey("src/retry.ts") };
export const NEWEST = aFileChange(TIP);
export const MIDDLE = aFileChange("5eed000000000000000000000000000000000000");
export const OLDEST = aFileChange("decade0000000000000000000000000000000000", {
	change: { kind: "added" },
});
export const EARLIER = { commit: MIDDLE.commit, path: pathKey("src/retry.ts") };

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
		sourcePath: pathKey(change.path),
		sourceLine: line,
		credit: "changed",
		boundary: false,
		before,
	};
}

export const BACKOFF = { commit: TIP, path: pathKey("src/backoff.ts") };
export const RENAME = aFileChange(TIP, {
	path: pathKey("src/backoff.ts"),
	change: { kind: "renamed", oldPath: pathKey("src/retry.ts"), edited: false },
});

const IMPLEMENTATION = makeFile("src/retry.ts");
const TEST = makeFile("src/retry.test.ts");
export const NOTES = makeFile("docs/retry.md", "New");
export const FILES_AT_TIP = [NOTES, IMPLEMENTATION, TEST];
export const FILES_EARLIER = [IMPLEMENTATION];

export const RETRY_TEST = { commit: TIP, path: pathKey("src/retry.test.ts") };
export const TEST_NEWEST = aFileChange(TIP, {
	path: pathKey("src/retry.test.ts"),
});
export const TEST_ADDED = aFileChange(
	"feed000000000000000000000000000000000000",
	{
		path: pathKey("src/retry.test.ts"),
		change: { kind: "added" },
	},
);

export const RETRY_LINES = { ...RETRY, lines: { first: 12, last: 13 } };
export const LINES_WRITTEN = aFileChange(TIP, {
	lines: { number: 13, text: "const max = 2500;", written: 1 },
});
export const LINES_CUT = aFileChange(MIDDLE.commit, {
	lines: { number: 14, text: "const base = 100;", written: 0 },
});
export const LINES_JOINED = aFileChange(OLDEST.commit);

export const COMMIT_DIFF = "retry.ts in c0ffee0";
export const SHOWN_AT_TIP: ShownFile = {
	side: { type: "commit", oid: TIP },
	path: pathKey("src/retry.ts"),
};

export function retryHistories(): FakeFileHistories {
	const histories = new FakeFileHistories();
	histories.seed(RETRY, [NEWEST, MIDDLE, OLDEST]);
	histories.seed(BACKOFF, [RENAME]);
	histories.seed(RETRY_TEST, [TEST_NEWEST, TEST_ADDED]);
	histories.seedFiles(TIP, FILES_AT_TIP);
	histories.seedFiles(MIDDLE.commit, FILES_EARLIER);
	histories.seedStarts(SHOWN_AT_TIP, [{ ...RETRY, change: TIP }]);
	histories.seedStarts({ ...SHOWN_AT_TIP, path: pathKey(RETRY_TEST.path) }, [
		{ ...RETRY_TEST, change: TIP },
	]);
	histories.seed(RETRY_LINES, [LINES_WRITTEN, LINES_CUT, LINES_JOINED]);

	return histories;
}

export function visitFrom(
	histories: FakeFileHistories,
	diff: string | null,
): FileHistoryVisit {
	return new FileHistoryVisit({ histories, diff: () => diff });
}

export async function readingTheTest(
	histories: FakeFileHistories,
): Promise<FileHistoryVisit> {
	const visit = visitFrom(histories, COMMIT_DIFF);
	await visit.press(pressTo(histories, RETRY));
	await visit.show(NEWEST);
	await visit.showFile(pathKey("src/retry.test.ts"));

	return visit;
}
