import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import { binaryFile } from "../../__tests__/helpers/diff-row-fixture.js";
import { ShownCommitDetail } from "../../__tests__/helpers/shown-commit-detail.js";
import CommitDetail from "./CommitDetail.svelte";

/** The line over the file list that counts the files and lines changed. */
function countsShown() {
	return {
		files: screen.getByText(/files? changed$/).textContent,
		added: screen.queryByText(/^\+\d/)?.textContent,
		removed: screen.queryByText(/^−\d/)?.textContent,
	};
}

describe(CommitDetail, () => {
	it("marks the open file in the file list", async () => {
		await ShownCommitDetail.show({ selectedFile: "src/lib/utils.ts" });

		expect(screen.getByRole("option", { selected: true })).toHaveAttribute(
			"data-path",
			"src/lib/utils.ts",
		);
	});

	describe("counting what the commit changed", () => {
		const stat = { insertions: 12, deletions: 3, files_changed: 2 };

		it("counts the files alone until the lines are counted", async () => {
			await ShownCommitDetail.show();

			expect(countsShown()).toEqual({ files: "2 files changed" });
		});

		it("counts the lines before any file's diff is read", async () => {
			await ShownCommitDetail.show({ stat });

			expect(countsShown()).toEqual({
				files: "2 files changed",
				added: "+12",
				removed: "−3",
			});
		});

		it("keeps the counts once one file's diff is read", async () => {
			const pane = await ShownCommitDetail.show({ stat });

			await pane.given({
				fileDiffs: [
					changedFile(
						[hunkWith("@@ -1,3 +1,4 @@", [added("new line", 2)])],
						"src/main.ts",
					),
					changedFile([], "src/lib/utils.ts"),
				],
			});

			expect(countsShown()).toEqual({
				files: "2 files changed",
				added: "+12",
				removed: "−3",
			});
		});

		it("counts a binary file with no lines", async () => {
			await ShownCommitDetail.show({
				stat: { insertions: 0, deletions: 0, files_changed: 1 },
				fileDiffs: [binaryFile()],
			});

			expect(countsShown()).toEqual({ files: "1 file changed" });
		});

		it("counts a rename as one file", async () => {
			await ShownCommitDetail.show({
				stat: { insertions: 1, deletions: 1, files_changed: 1 },
				fileDiffs: [
					{
						...changedFile([], "code/math-util.ts"),
						old_path: "code/util.ts",
						status: "Renamed",
					},
				],
			});

			expect(countsShown()).toEqual({
				files: "1 file changed",
				added: "+1",
				removed: "−1",
			});
		});
	});
});
