import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { changedFile, PATH } from "../../__tests__/helpers/changed-file.js";
import { loadWith } from "../../__tests__/helpers/diff-load.js";
import { nonMergeCommit } from "../../__tests__/helpers/diff-panel-files.js";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { threadOn } from "../../__tests__/helpers/diff-row-fixture.js";
import { threadsWith } from "../../__tests__/helpers/diff-threads.js";
import { showDiffViewer } from "../../__tests__/helpers/diff-viewer.js";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { press } from "../../__tests__/helpers/press-button.js";
import type { FileDiff } from "../../lib/command-replies.js";
import DiffViewer from "./DiffViewer.svelte";

const unchangedReadme = changedFile([], "README.md");
const renamedReadme: FileDiff = {
	...changedFile([], "docs/README.md"),
	old_path: "README.md",
	status: "Renamed",
};

describe(DiffViewer, () => {
	describe("with a file that has no hunks", () => {
		it("says there are no changes to show", async () => {
			await showDiffViewer({ fileDiffs: [unchangedReadme] });

			expect(
				screen.getByRole("region", { name: "No changes to show" }),
			).toHaveTextContent("This file has no diff here.");
		});

		it("says a file renamed with its content unchanged was renamed", async () => {
			await showDiffViewer({ fileDiffs: [renamedReadme] });

			expect(
				screen.getByRole("region", { name: "Renamed without changes" }),
			).toHaveTextContent("This file's content matches README.md.");
		});

		it("offers no whitespace to show while whitespace counts", async () => {
			await showDiffViewer({ fileDiffs: [unchangedReadme] });

			expect(
				screen.queryByRole("button", { name: "Show whitespace changes" }),
			).toBeNull();
		});

		it("says nothing about changes while the file loads", async () => {
			await showDiffViewer({
				load: loadWith({ loading: true }),
				fileDiffs: [unchangedReadme],
			});

			expect(screen.queryByText("No changes to show")).toBeNull();
		});

		describe("when whitespace is ignored", () => {
			it("says ignoring it left nothing to show", async () => {
				await showDiffViewer({
					preferences: preferencesWith({ ignoreWhitespace: true }),
					fileDiffs: [unchangedReadme],
				});

				expect(
					screen.getByRole("region", { name: "No changes to show" }),
				).toHaveTextContent("Nothing is left to show with whitespace ignored.");
			});

			it("says a rename matches its old content only then", async () => {
				await showDiffViewer({
					preferences: preferencesWith({ ignoreWhitespace: true }),
					fileDiffs: [renamedReadme],
				});

				expect(
					screen.getByRole("region", { name: "Renamed without changes" }),
				).toHaveTextContent(
					"This file's content matches README.md once whitespace is ignored.",
				);
			});

			it.each([
				{ what: "an unchanged file", file: unchangedReadme },
				{ what: "a rename", file: renamedReadme },
			])("shows whitespace again from $what", async ({ file }) => {
				FakePreferences.install();
				const preferences = preferencesWith({ ignoreWhitespace: true });
				await showDiffViewer({ preferences, fileDiffs: [file] });

				await press("Show whitespace changes");

				expect(preferences.ignoreWhitespace).toBe(false);
			});
		});
	});

	describe("on a file the selected commit does not change", () => {
		const outsideTheCommit = {
			diffKind: "commit",
			commitDetail: nonMergeCommit,
			selectedPath: PATH,
		} as const;

		it("says the file has no diff over its threads", async () => {
			await showDiffViewer({
				...outsideTheCommit,
				threads: threadsWith({
					all: [threadOn("on a dropped file", "New", 9)],
				}),
			});

			expect(
				screen.getByRole("region", { name: "No changes to show" }),
			).toHaveTextContent("This file has no diff here.");
			expect(screen.getByText("on a dropped file")).toBeInTheDocument();
		});

		it("draws no thread the review filter hides", async () => {
			await showDiffViewer({
				...outsideTheCommit,
				threads: threadsWith({
					all: [threadOn("on a dropped file", "New", 9)],
					filter: "none",
				}),
			});

			expect(screen.queryByText("on a dropped file")).toBeNull();
		});

		it("says nothing about changes while the commit's files load", async () => {
			await showDiffViewer({
				...outsideTheCommit,
				load: loadWith({ loading: true }),
			});

			expect(screen.queryByText("No changes to show")).toBeNull();
		});
	});
});
