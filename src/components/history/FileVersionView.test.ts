import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { FakeFileVersions } from "../../__tests__/helpers/fake-file-versions.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { FakeFileHistories } from "../../__tests__/helpers/history/fake-file-histories.js";
import {
	RETRY,
	RETRY_TEST,
} from "../../__tests__/helpers/history/retry-histories.js";
import {
	aTableOf,
	COMMIT,
	readingTheImplementation,
	showVersion,
	TABLE,
} from "../../__tests__/helpers/history/shown-version.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { atTop } from "../../lib/diff/diff-reading-place.svelte.js";
import { VersionRead } from "../../lib/diff/file-version.svelte.js";
import { displayPath } from "../../lib/files/file-status.js";
import { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import FileVersionView from "./FileVersionView.svelte";

describe(FileVersionView, () => {
	beforeEach(() => {
		stubLayout({ width: 900, height: 600 });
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
				sourcePath: TABLE.path,
				sourceLine: 3003,
			},
			{ side: { type: "commit", oid: COMMIT }, path: TABLE.path },
		);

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

		expect(await screen.findAllByText("row 3003")).not.toHaveLength(0);
		expect(screen.queryAllByText("row 1")).toHaveLength(0);
	});

	it("shows the history open while the version shows the history's file", async () => {
		const { visit, versions } = await readingTheImplementation();

		showVersion(visit, versions);

		expect(
			await screen.findByRole("button", { name: "File history" }),
		).toHaveAttribute("aria-pressed", "true");
	});

	it("closes the history from the toolbar", async () => {
		const { visit, versions } = await readingTheImplementation();
		showVersion(visit, versions);

		await fireEvent.click(
			await screen.findByRole("button", { name: "File history" }),
		);

		expect(visit.file).toBeNull();
	});

	it("lists the history of another file of the version's commit from the toolbar", async () => {
		const { visit, versions } = await readingTheImplementation();
		await visit.showFile(RETRY_TEST.path);
		showVersion(visit, versions);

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
			file: { ...table.file, path: displayPath(RETRY.path) },
		});
		const read = new VersionRead({ versions });
		await read.read(RETRY, new DiffPreferences().requestOptions("full"));

		render(FileVersionView, {
			props: {
				visit,
				read,
				repoPath: "/repo",
				diffPreferences: new DiffPreferences(),
				contentMode: "full",
				oncontentmodechange: () => {},
				resumeAt: {
					...atTop(),
					line: { path: displayPath(RETRY.path), oldLine: null, newLine: 2500 },
				},
				keysActive: true,
			},
			context: clockContext(),
		});

		expect(await screen.findAllByText("row 2500")).not.toHaveLength(0);
		expect(screen.queryAllByText("row 1")).toHaveLength(0);
	});
});
