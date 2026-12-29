import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { countsShown } from "../../__tests__/helpers/file-counts.js";
import { renamedFrom } from "../../__tests__/helpers/shown-changed-files.js";
import { ShownCommitDetail } from "../../__tests__/helpers/shown-commit-detail.js";
import { pathKey } from "../../lib/files/file-status.js";
import { lineCountsOf } from "../../lib/files/line-counts.js";
import CommitDetail from "./CommitDetail.svelte";

describe(CommitDetail, () => {
	it("marks the open file in the file list", async () => {
		await ShownCommitDetail.show({ selectedFile: pathKey("src/lib/utils.ts") });

		expect(screen.getByRole("option", { selected: true })).toHaveAttribute(
			"data-path",
			"src/lib/utils.ts",
		);
	});

	describe("counting what the commit changed", () => {
		const lineCounts = lineCountsOf([
			{ path: "src/main.ts", insertions: 10, deletions: 3 },
			{ path: "src/lib/utils.ts", insertions: 2, deletions: 0 },
		]);

		it("counts the files alone until the lines are counted", async () => {
			await ShownCommitDetail.show();

			expect(countsShown()).toEqual({ files: "2 files changed" });
		});

		it("counts the lines before any file's diff is read", async () => {
			await ShownCommitDetail.show({ lineCounts });

			expect(countsShown()).toEqual({
				files: "2 files changed",
				added: "+12",
				removed: "−3",
			});
		});

		it("counts a binary file with no lines", async () => {
			await ShownCommitDetail.show({
				lineCounts: lineCountsOf([
					{ path: "assets/logo.png", insertions: 0, deletions: 0 },
				]),
				files: [makeFile("assets/logo.png")],
			});

			expect(countsShown()).toEqual({ files: "1 file changed" });
		});

		it("counts a rename as one file", async () => {
			await ShownCommitDetail.show({
				lineCounts: lineCountsOf([
					{ path: "code/math-util.ts", insertions: 1, deletions: 1 },
				]),
				files: [renamedFrom("code/util.ts", "code/math-util.ts")],
			});

			expect(countsShown()).toEqual({
				files: "1 file changed",
				added: "+1",
				removed: "−1",
			});
		});
	});
});
