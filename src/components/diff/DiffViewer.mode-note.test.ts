import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { oneAddedLine } from "../../__tests__/helpers/changed-file.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { showDiffViewer } from "../../__tests__/helpers/diff/diff-viewer.js";
import type { FileMode } from "../../lib/command-replies.js";
import DiffViewer from "./DiffViewer.svelte";

const edited = oneAddedLine("echo hi");
const madeExecutable = { ...edited, new_mode: "Executable" } as const;

interface Modes {
	readonly old_mode: FileMode | null;
	readonly new_mode: FileMode | null;
}

describe(DiffViewer, () => {
	describe("with lines of a file that has more to say than its lines", () => {
		it.each<Modes & { words: string }>([
			{
				old_mode: "Plain",
				new_mode: "Executable",
				words: "This file is now executable",
			},
			{
				old_mode: "Executable",
				new_mode: "Plain",
				words: "This file is no longer executable",
			},
			{
				old_mode: null,
				new_mode: "Link",
				words: "This file is a symbolic link",
			},
			{
				old_mode: "Link",
				new_mode: "Link",
				words: "This file is a symbolic link",
			},
			{
				old_mode: "Link",
				new_mode: null,
				words: "This file was a symbolic link",
			},
			{
				old_mode: "Plain",
				new_mode: "Link",
				words: "This file is now a symbolic link",
			},
			{
				old_mode: "Link",
				new_mode: "Executable",
				words: "This file is no longer a symbolic link",
			},
		])(
			"says '$words' above them from $old_mode to $new_mode",
			async ({ words, ...modes }) => {
				await showDiffViewer({ file: { ...edited, ...modes } });

				expect(screen.getByText(words)).toBeInTheDocument();
				expect(screen.getByText("echo hi")).toBeInTheDocument();
			},
		);

		it("says so in the split layout too", async () => {
			await showDiffViewer({
				preferences: preferencesWith({ layoutMode: "split" }),
				file: madeExecutable,
			});

			expect(
				screen.getByText("This file is now executable"),
			).toBeInTheDocument();
		});
	});

	it.each<Modes>([
		{ old_mode: "Plain", new_mode: "Plain" },
		{ old_mode: "Executable", new_mode: "Executable" },
		{ old_mode: null, new_mode: "Executable" },
		{ old_mode: "Executable", new_mode: null },
	])("says nothing from $old_mode to $new_mode", async (modes) => {
		await showDiffViewer({ file: { ...edited, ...modes } });

		expect(screen.queryByText(/This file/)).toBeNull();
	});

	it("says it once for a file whose mode alone changed", async () => {
		await showDiffViewer({ file: { ...madeExecutable, hunks: [] } });

		expect(screen.getAllByText(/now executable/)).toHaveLength(1);
	});
});
