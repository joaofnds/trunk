import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { changedFile, PATH } from "../../__tests__/helpers/changed-file.js";
import { nonMergeCommit } from "../../__tests__/helpers/diff/diff-panel-files.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { threadsWith } from "../../__tests__/helpers/diff/diff-threads.js";
import { showDiffViewer } from "../../__tests__/helpers/diff/diff-viewer.js";
import { imagesShown } from "../../__tests__/helpers/diff/images-shown.js";
import {
	binaryFile,
	threadOn,
} from "../../__tests__/helpers/diff-row-fixture.js";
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

describe(DiffViewer, () => {
	describe("with a file that has no hunks", () => {
		it("says there are no changes to show", async () => {
			await showDiffViewer({ file: unchangedReadme });

			expect(
				screen.getByRole("region", { name: "No changes to show" }),
			).toHaveTextContent("This file has no diff here.");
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

			it("shows them again", async () => {
				FakePreferences.install();
				const preferences = preferencesWith({ ignoreWhitespace: true });
				await showDiffViewer({ preferences, file: respacedReadme });

				await press("Show Whitespace Changes");

				expect(preferences.ignoreWhitespace.value).toBe(false);
			});
		});
	});

	describe("with a binary file", () => {
		const font: FileDiff = {
			...binaryFile(),
			path: "assets/font.woff2",
			old_size: 1200,
			new_size: 3400,
		};

		it.each(["inline", "split"] as const)(
			"says its size on each side in the %s layout",
			async (layoutMode) => {
				await showDiffViewer({
					preferences: preferencesWith({ layoutMode }),
					file: font,
				});

				expect(
					screen.getByRole("region", { name: "Binary file changed" }),
				).toHaveTextContent("Its size went from 1.2 KB to 3.4 KB.");
				expect(imagesShown()).toEqual({});
			},
		);

		it("shows the threads on it", async () => {
			await showDiffViewer({
				file: { ...font, path: PATH },
				threads: threadsWith({ all: [threadOn("which font?", "New", 1)] }),
			});

			expect(screen.getByText("which font?")).toBeInTheDocument();
		});

		it("stays on screen while the diff loads again", async () => {
			await showDiffViewer({ loading: true, file: font });

			expect(
				screen.getByRole("region", { name: "Binary file changed" }),
			).toBeInTheDocument();
			expect(screen.queryByText("Loading diff…")).toBeNull();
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
