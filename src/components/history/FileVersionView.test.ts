import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	aChangedFile,
	added,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import {
	aFileChange,
	FakeFileHistories,
} from "../../__tests__/helpers/fake-file-histories.js";
import {
	aVersionContent,
	FakeFileVersions,
} from "../../__tests__/helpers/fake-file-versions.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { restoreLayout, stubLayout } from "../../__tests__/helpers/layout-stub";
import { pressTo } from "../../__tests__/helpers/press-to.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { atTop } from "../../lib/diff/diff-reading-place.svelte.js";
import { pathKey } from "../../lib/files/file-status.js";
import { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import { VersionRead } from "../../lib/history/file-version.svelte.js";
import FileVersionView from "./FileVersionView.svelte";

const COMMIT = "7ab1e00000000000000000000000000000000000";
const TABLE = { commit: COMMIT, path: pathKey("src/table.ts") };

const TIP = "c0ffee0000000000000000000000000000000000";
const RETRY = { commit: TIP, path: pathKey("src/retry.ts") };
const RETRY_TEST = { commit: TIP, path: pathKey("src/retry.test.ts") };

/** A visit reading the version of src/retry.ts at TIP, a commit that also
 *  changed its test. */
async function readingTheImplementation() {
	const histories = new FakeFileHistories();
	histories.seed(RETRY, [aFileChange(TIP)]);
	histories.seed(RETRY_TEST, [
		aFileChange(TIP, { path: pathKey(RETRY_TEST.path) }),
	]);
	histories.seedStarts(
		{ side: { type: "commit", oid: TIP }, path: pathKey(RETRY_TEST.path) },
		[{ ...RETRY_TEST, change: TIP }],
	);
	histories.seedFiles(TIP, [
		aChangedFile(RETRY.path),
		aChangedFile(RETRY_TEST.path),
	]);
	const versions = new FakeFileVersions();
	versions.seed(RETRY);
	versions.seed(RETRY_TEST);
	const visit = new FileHistoryVisit({ histories, diff: () => "diff" });
	await visit.press(pressTo(histories, RETRY));
	await visit.show(aFileChange(TIP));
	return { visit, versions };
}

function viewOf(visit: FileHistoryVisit, versions: FakeFileVersions) {
	render(FileVersionView, {
		props: {
			visit,
			read: new VersionRead({ versions }),
			repoPath: "/repo",
			diffPreferences: DiffPreferences.defaults(),
			contentMode: "full",
			oncontentmodechange: () => {},
			resumeAt: null,
			reviewFilter: "none",
			keysActive: true,
		},
		context: clockContext(),
	});
}

function aTableOf(rows: number) {
	const content = aVersionContent(TABLE);
	const lines = Array.from({ length: rows }, (_, i) =>
		added(`row ${i + 1}`, i + 1),
	);
	const [file] = content.files;
	const hunk = hunkWith(`@@ -0,0 +1,${rows} @@`, lines);

	return {
		...content,
		files: [{ ...file, status: "Added" as const, hunks: [hunk] }],
	};
}

describe("FileVersionView", () => {
	beforeEach(() => {
		stubLayout({ width: 900, height: 600 });
		Element.prototype.scrollIntoView = () => {};
	});

	afterEach(() => {
		restoreLayout();
		// jsdom has no scrollIntoView of its own to put back.
		Reflect.deleteProperty(Element.prototype, "scrollIntoView");
	});

	it("opens the version a credit leads to at the credited line", async () => {
		const versions = new FakeFileVersions();
		versions.seed(TABLE, aTableOf(4000));
		const visit = new FileHistoryVisit({
			histories: new FakeFileHistories(),
			diff: () => "diff",
		});
		void visit.showLastChange(
			{
				...aLineAuthor("Bo Chen"),
				commit: COMMIT,
				sourcePath: pathKey(TABLE.path),
				sourceLine: 3003,
			},
			{ side: { type: "commit", oid: COMMIT }, path: TABLE.path },
		);

		render(FileVersionView, {
			props: {
				visit,
				read: new VersionRead({ versions }),
				repoPath: "/repo",
				diffPreferences: DiffPreferences.defaults(),
				contentMode: "full",
				oncontentmodechange: () => {},
				resumeAt: null,
				reviewFilter: "none",
				keysActive: true,
			},
			context: clockContext(),
		});

		expect(await screen.findAllByText("row 3003")).not.toHaveLength(0);
		expect(screen.queryAllByText("row 1")).toHaveLength(0);
	});

	it("shows the history open while the version shows the history's file", async () => {
		const { visit, versions } = await readingTheImplementation();

		viewOf(visit, versions);

		expect(
			await screen.findByRole("button", { name: "File history" }),
		).toHaveAttribute("aria-pressed", "true");
	});

	it("closes the history from the toolbar", async () => {
		const { visit, versions } = await readingTheImplementation();
		viewOf(visit, versions);

		await fireEvent.click(
			await screen.findByRole("button", { name: "File history" }),
		);

		expect(visit.file).toBeNull();
	});

	it("lists the history of another file of the version's commit from the toolbar", async () => {
		const { visit, versions } = await readingTheImplementation();
		await visit.showFile(RETRY_TEST.path);
		viewOf(visit, versions);

		await fireEvent.click(
			await screen.findByRole("button", { name: "File history" }),
		);

		await waitFor(() => expect(visit.file).toEqual(RETRY_TEST));
	});

	it("opens again at the line the reader left it at", async () => {
		const { visit, versions } = await readingTheImplementation();
		const table = aTableOf(4000);
		versions.seed(RETRY, {
			...table,
			files: [{ ...table.files[0], path: RETRY.path }],
		});
		const read = new VersionRead({ versions });
		await read.read(RETRY, DiffPreferences.defaults().requestOptions("full"));

		render(FileVersionView, {
			props: {
				visit,
				read,
				repoPath: "/repo",
				diffPreferences: DiffPreferences.defaults(),
				contentMode: "full",
				oncontentmodechange: () => {},
				resumeAt: {
					...atTop(),
					line: { path: RETRY.path, oldLine: null, newLine: 2500 },
				},
				reviewFilter: "none",
				keysActive: true,
			},
			context: clockContext(),
		});

		expect(await screen.findAllByText("row 2500")).not.toHaveLength(0);
		expect(screen.queryAllByText("row 1")).toHaveLength(0);
	});
});
