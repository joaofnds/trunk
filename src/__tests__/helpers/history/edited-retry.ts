import type { ShownFile } from "../../../lib/files/shown-file.js";
import type { HistoryScope } from "../../../lib/history/file-history.js";
import { aFileChange, type FakeFileHistories } from "./fake-file-histories.js";
import {
	MIDDLE,
	NEWEST,
	OLDEST,
	RETRY,
	retryHistories,
} from "./retry-histories.js";

export const EDITED: ShownFile = {
	side: { type: "workingTree" },
	path: RETRY.path,
};
export const COMMITTED = aFileChange(
	"facade0000000000000000000000000000000000",
	{ summary: "Cap the delay" },
);
export const AFTER_COMMIT: HistoryScope = {
	commit: COMMITTED.commit,
	path: RETRY.path,
};

export function editedHistories(): FakeFileHistories {
	const histories = retryHistories();
	histories.seedStarts(EDITED, [{ ...RETRY, change: null }]);
	histories.seed(AFTER_COMMIT, [COMMITTED, NEWEST, MIDDLE, OLDEST]);

	return histories;
}

export function commitTheEdit(histories: FakeFileHistories): void {
	histories.seedStarts(EDITED, [{ ...AFTER_COMMIT, change: null }]);
}
