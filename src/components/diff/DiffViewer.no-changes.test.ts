import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { changedFile, PATH } from "../../__tests__/helpers/changed-file.js";
import { nonMergeCommit } from "../../__tests__/helpers/diff/diff-panel-files.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { threadsWith } from "../../__tests__/helpers/diff/diff-threads.js";
import { showDiffViewer } from "../../__tests__/helpers/diff/diff-viewer.js";
import { threadOn } from "../../__tests__/helpers/diff-row-fixture.js";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { press } from "../../__tests__/helpers/press-button.js";
import type { FileDiff } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";
import DiffViewer from "./DiffViewer.svelte";

const unchangedReadme = changedFile([], "README.md");
const respacedReadme: FileDiff = {
	...unchangedReadme,
	hidden_whitespace_changes: 3,
};
const renamedReadme: FileDiff = {
	...changedFile([], "docs/README.md"),
	old_path: "README.md",
	status: "Renamed",
};

describe(DiffViewer, () => {
	describe("with a file that has no hunks", () => {
		it("says there are no changes to show", async () => {
			await showDiffViewer({ file: unchangedReadme });

			expect(
				screen.getByRole("region", { name: "No changes to show" }),
			).toHaveTextContent("This file has no diff here.");
		});

		it("says a file renamed with its content unchanged was renamed", async () => {
			await showDiffViewer({ file: renamedReadme });

			expect(
				screen.getByRole("region", { name: "Renamed without changes" }),
			).toHaveTextContent("This file's content matches README.md.");
		});

		it("offers no whitespace to show where none is hidden", async () => {
			await showDiffViewer({
				preferences: preferencesWith({ ignoreWhitespace: true }),
				file: unchangedReadme,
			});

			expect(
				screen.queryByRole("button", { name: "Show Whitespace Changes" }),
			).toBeNull();
		});

		it("says nothing about changes while the file loads", async () => {
			await showDiffViewer({
				loading: true,
				file: unchangedReadme,
			});

			expect(screen.queryByText("No changes to show")).toBeNull();
		});

		describe("when whitespace changes are hidden", () => {
			it("says how many there are", async () => {
				await showDiffViewer({ file: respacedReadme });

				expect(
					screen.getByRole("region", { name: "Only whitespace changed" }),
				).toHaveTextContent("3 whitespace changes are hidden.");
			});

			it("says a renamed file has them too", async () => {
				await showDiffViewer({
					file: { ...renamedReadme, hidden_whitespace_changes: 1 },
				});

				expect(
					screen.getByRole("region", { name: "Only whitespace changed" }),
				).toHaveTextContent(
					"Renamed from README.md. 1 whitespace change is hidden.",
				);
			});

			it("shows them again", async () => {
				FakePreferences.install();
				const preferences = preferencesWith({ ignoreWhitespace: true });
				await showDiffViewer({ preferences, file: respacedReadme });

				await press("Show Whitespace Changes");

				expect(preferences.ignoreWhitespace.value).toBe(false);
			});
		});
	});

	describe("on a file the selected commit does not change", () => {
		const outsideTheCommit = {
			kind: "commit",
			commitDetail: nonMergeCommit,
			path: pathKey(PATH),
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
				loading: true,
			});

			expect(screen.queryByText("No changes to show")).toBeNull();
		});
	});
});
