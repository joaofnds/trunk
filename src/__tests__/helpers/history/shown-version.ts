import { render } from "@testing-library/svelte";
import FileVersionView from "../../../components/history/FileVersionView.svelte";
import { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import { VersionRead } from "../../../lib/diff/file-version.svelte.js";
import { displayPath, pathKey } from "../../../lib/files/file-status.js";
import { FileHistoryVisit } from "../../../lib/history/file-history-visit.svelte.js";
import { added, hunkWith } from "../changed-file.js";
import { clockContext } from "../clock-context.js";
import { makeFile } from "../factories.js";
import { aVersionContent, FakeFileVersions } from "../fake-file-versions.js";
import { aFileChange, FakeFileHistories } from "./fake-file-histories.js";
import { pressTo } from "./press-to.js";
import { RETRY, RETRY_TEST, TIP } from "./retry-histories.js";

export const COMMIT = "7ab1e00000000000000000000000000000000000";

export const TABLE = { commit: COMMIT, path: pathKey("src/table.ts") };

export async function readingTheImplementation() {
	const histories = new FakeFileHistories();
	histories.seed(RETRY, [aFileChange(TIP)]);
	histories.seed(RETRY_TEST, [aFileChange(TIP, { path: RETRY_TEST.path })]);
	histories.seedStarts(
		{ side: { type: "commit", oid: TIP }, path: RETRY_TEST.path },
		[{ ...RETRY_TEST, change: TIP }],
	);
	histories.seedFiles(TIP, [
		makeFile(displayPath(RETRY.path)),
		makeFile(displayPath(RETRY_TEST.path)),
	]);
	const versions = new FakeFileVersions();
	versions.seed(RETRY);
	versions.seed(RETRY_TEST);
	const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
	await visit.press(pressTo(histories, RETRY));
	await visit.show(aFileChange(TIP));

	return { visit, versions };
}

export function showVersion(
	visit: FileHistoryVisit,
	versions: FakeFileVersions,
) {
	render(FileVersionView, {
		props: {
			visit,
			read: new VersionRead({ versions }),
			repoPath: "/repo",
			diffPreferences: new DiffPreferences(),
			contentMode: "full",
			oncontentmodechange: () => {},
			resumeAt: null,
			keysActive: true,
		},
		context: clockContext(),
	});
}

export function aTableOf(rows: number) {
	const { detail, file } = aVersionContent(TABLE);
	const lines = Array.from({ length: rows }, (_, i) =>
		added(`row ${i + 1}`, i + 1),
	);
	const hunk = hunkWith(`@@ -0,0 +1,${rows} @@`, lines);

	return {
		detail,
		file: { ...file, status: "New" as const, hunks: [hunk] },
	};
}
