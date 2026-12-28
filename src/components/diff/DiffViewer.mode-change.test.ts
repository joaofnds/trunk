import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { oneAddedLine } from "../../__tests__/helpers/changed-file.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { showDiffViewer } from "../../__tests__/helpers/diff/diff-viewer.js";
import DiffViewer from "./DiffViewer.svelte";

const edited = oneAddedLine("echo hi");

describe(DiffViewer, () => {
	describe("with an edit that comes with a new mode", () => {
		it.each([
			[true, "This file is now executable"],
			[false, "This file is no longer executable"],
		])(
			"says so above the lines when executable is %s",
			async (executable, words) => {
				await showDiffViewer({ file: { ...edited, executable } });

				expect(screen.getByText(words)).toBeInTheDocument();
				expect(screen.getByText("echo hi")).toBeInTheDocument();
			},
		);

		it("says so in the split layout too", async () => {
			await showDiffViewer({
				preferences: preferencesWith({ layoutMode: "split" }),
				file: { ...edited, executable: true },
			});

			expect(
				screen.getByText("This file is now executable"),
			).toBeInTheDocument();
		});
	});

	it("says nothing of a mode the edit kept", async () => {
		await showDiffViewer({ file: edited });

		expect(screen.queryByText(/executable/)).toBeNull();
	});

	it("says it once for a file whose mode alone changed", async () => {
		await showDiffViewer({ file: { ...edited, hunks: [], executable: true } });

		expect(screen.getAllByText(/now executable/)).toHaveLength(1);
	});
});
