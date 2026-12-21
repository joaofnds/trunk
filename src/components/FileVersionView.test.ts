import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	aChangedFile,
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import {
	aVersionContent,
	FakeFileVersions,
} from "../__tests__/helpers/fake-file-versions.js";
import { aLineAuthor } from "../__tests__/helpers/fake-line-authors.js";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub";
import { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import { VersionRead } from "../lib/file-version.svelte.js";
import type { DiffLine } from "../lib/types.js";
import FileVersionView from "./FileVersionView.svelte";

import "../__tests__/helpers/tauri-mock";

const COMMIT = "7ab1e00000000000000000000000000000000000";
const TABLE = { commit: COMMIT, path: "src/table.ts" };

const TIP = "c0ffee0000000000000000000000000000000000";
const RETRY = { commit: TIP, path: "src/retry.ts" };
const RETRY_TEST = { commit: TIP, path: "src/retry.test.ts" };

/** A visit reading the version of src/retry.ts at TIP, a commit that also
 *  changed its test. */
async function readingTheImplementation() {
	const histories = new FakeFileHistories();
	histories.seed(RETRY, [aFileChange(TIP)]);
	histories.seed(RETRY_TEST, [aFileChange(TIP, { path: RETRY_TEST.path })]);
	histories.seedFiles(TIP, [
		aChangedFile(RETRY.path),
		aChangedFile(RETRY_TEST.path),
	]);
	const versions = new FakeFileVersions();
	versions.seed(RETRY);
	versions.seed(RETRY_TEST);
	const visit = new FileHistoryVisit({ histories });
	await visit.open(RETRY);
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
			reviewFilter: "none",
			keysActive: true,
			onshowcommit: () => {},
		},
	});
}

function aTableOf(rows: number) {
	const content = aVersionContent(TABLE);
	const lines: DiffLine[] = Array.from({ length: rows }, (_, i) => ({
		origin: "Add",
		content: `row ${i + 1}`,
		old_lineno: null,
		new_lineno: i + 1,
		spans: [],
	}));
	const [file] = content.files;
	const hunk = {
		header: `@@ -0,0 +1,${rows} @@`,
		old_start: 0,
		old_lines: 0,
		new_start: 1,
		new_lines: rows,
		lines,
	};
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
		const visit = new FileHistoryVisit({ histories: new FakeFileHistories() });
		void visit.showLastChange({
			...aLineAuthor("Bo Chen"),
			commit: COMMIT,
			sourcePath: TABLE.path,
			sourceLine: 3003,
		});

		render(FileVersionView, {
			props: {
				visit,
				read: new VersionRead({ versions }),
				repoPath: "/repo",
				diffPreferences: DiffPreferences.defaults(),
				reviewFilter: "none",
				keysActive: true,
				onshowcommit: () => {},
			},
		});

		expect(await screen.findAllByText("row 3003")).not.toHaveLength(0);
		expect(screen.queryAllByText("row 1")).toHaveLength(0);
	});

	it("leads from the commit a version comes from to that commit in the graph", async () => {
		const versions = new FakeFileVersions();
		versions.seed(TABLE, aTableOf(3));
		const visit = new FileHistoryVisit({ histories: new FakeFileHistories() });
		void visit.showLastChange({
			...aLineAuthor("Bo Chen"),
			commit: COMMIT,
			sourcePath: TABLE.path,
			sourceLine: 1,
		});
		const onshowcommit = vi.fn();
		render(FileVersionView, {
			props: {
				visit,
				read: new VersionRead({ versions }),
				repoPath: "/repo",
				diffPreferences: DiffPreferences.defaults(),
				reviewFilter: "none",
				keysActive: true,
				onshowcommit,
			},
		});

		await fireEvent.click(
			await screen.findByRole("button", { name: "Change 7ab1e00" }),
		);

		expect(onshowcommit).toHaveBeenCalledWith(COMMIT);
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

	it("follows another file of the version's commit into a history of its own", async () => {
		const { visit, versions } = await readingTheImplementation();
		await visit.showFile(RETRY_TEST.path);
		viewOf(visit, versions);

		await fireEvent.click(
			await screen.findByRole("button", { name: "Follow file" }),
		);

		expect(visit.file).toEqual(RETRY_TEST);
		expect(visit.followedFrom).toEqual({ ...RETRY, line: null });
	});
});
