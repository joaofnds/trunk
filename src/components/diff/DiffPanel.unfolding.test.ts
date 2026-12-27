import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { unchanged } from "../../__tests__/helpers/changed-file.js";
import { pressLine } from "../../__tests__/helpers/diff/diff-lines.js";
import {
	shiftDiffLines,
	testDiff,
} from "../../__tests__/helpers/diff/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff/diff-panel-host.js";
import {
	foldedFile,
	openFolded,
	unfoldAbove,
} from "../../__tests__/helpers/diff/folded-diff.js";
import { openTwoChangesApart } from "../../__tests__/helpers/diff/two-changes-apart.js";
import { DIFF_LINE, SPLIT_ROW } from "../../__tests__/helpers/diff-parts.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { press } from "../../__tests__/helpers/press-button.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { FileDiff } from "../../lib/command-replies.js";
import DiffPanel from "./DiffPanel.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe(DiffPanel, () => {
	describe("lines unfolded above a hunk", () => {
		const full = {
			...testDiff,
			hunks: [
				{
					...testDiff.hunks[0],
					old_lines: 5,
					new_lines: 6,
					lines: [
						unchanged("first", 1),
						unchanged("second", 2),
						...foldedFile.hunks[0].lines,
					],
				},
			],
		} satisfies FileDiff;

		it.each([
			["inline", 1],
			["split", 2],
		] as const)(
			"shows them on demand in %s, under a header that spans them",
			async (layout, columns) => {
				openFolded(async () => full, layout);

				await unfoldAbove();

				expect(screen.getByText("@@ -1,5 +1,6 @@")).toBeVisible();
				expect(screen.getAllByText("second")).toHaveLength(columns);
			},
		);

		it.each(["inline", "split"] as const)(
			"folds them away again in %s",
			async (layout) => {
				openFolded(async () => full, layout);
				await unfoldAbove();

				await press("Collapse unchanged lines");

				expect(screen.queryByText("second")).toBeNull();
				expect(screen.getByText("@@ -3,3 +3,4 @@")).toBeVisible();
			},
		);

		it("are not offered where the whole file cannot be read", () => {
			openFolded(null);

			expect(
				screen.queryByRole("button", { name: "Show 2 unchanged lines above" }),
			).toBeNull();
		});

		it("reads the whole file once, when first asked for them", async () => {
			const reads: string[] = [];
			openFolded(async () => {
				reads.push(foldedFile.path);
				return full;
			});
			const readBefore = Array.from(reads);
			await unfoldAbove();
			await press("Collapse unchanged lines");

			await unfoldAbove();

			expect(readBefore).toEqual([]);
			expect(reads).toEqual([foldedFile.path]);
		});

		describe("between two changes further apart than one step shows", () => {
			beforeEach(openTwoChangesApart);

			it("appear nearest to the lower change first", async () => {
				await press("Show 20 unchanged lines above");

				expect(screen.queryByText("gap 1")).toBeNull();
				expect(screen.getAllByText("gap 2")).toHaveLength(2);
			});

			it("join the two changes under one header once the last is shown", async () => {
				await press("Show 20 unchanged lines above");

				await press("Show 1 unchanged line above");

				expect(screen.getAllByText("gap 1")).toHaveLength(2);
				expect(screen.getByText("@@ -4,22 +5,23 @@")).toBeVisible();
				expect(
					screen.queryByRole("button", { name: /Show .* unchanged/ }),
				).toBeNull();
			});

			it("leave a removed line beside the line that replaced it", async () => {
				await press("Show 20 unchanged lines above");

				expect(
					screen.getByText("user.name").closest(SPLIT_ROW),
				).toHaveTextContent("user.fullName");
			});
		});

		it("keeps keyboard focus while fetching and after showing the last lines", async () => {
			const read = Promise.withResolvers<FileDiff>();
			openFolded(() => read.promise);
			const button = screen.getByRole("button", {
				name: "Show 2 unchanged lines above",
			});
			button.focus();

			await unfoldAbove();
			expect(button).toBeEnabled();
			expect(button).toHaveAttribute("aria-busy", "true");
			read.resolve(full);

			await waitFor(() =>
				expect(
					screen.getByRole("button", { name: "Collapse unchanged lines" }),
				).toHaveFocus(),
			);
		});

		it("reveals nearby lines when the full diff omits the beginning of a large file", async () => {
			openFolded(
				async () => shiftDiffLines(full, 120000),
				"inline",
				shiftDiffLines(foldedFile, 120000),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Show 20 unchanged lines above" }),
			);

			expect(screen.getByText("second")).toBeVisible();
			expect(
				screen.getByRole("button", { name: "Collapse unchanged lines" }),
			).toBeEnabled();
		});

		it("keeps the selection on the changed line while unfolding above it", async () => {
			openFolded(async () => full);
			await pressLine("const x = 2;");

			await unfoldAbove();

			expect(screen.getByText("const x = 2;").closest(DIFF_LINE)).toHaveClass(
				"in-selection",
			);
		});

		it("drops expanded indices when another tab switches the content mode", async () => {
			const { rerender } = openFolded(async () => full);
			await unfoldAbove();
			await pressLine("const y = 3;");
			expect(
				screen.getByRole("button", { name: "Stage Lines (1)" }),
			).toBeEnabled();
			await fireEvent.click(
				screen.getByRole("button", { name: /^Comment Lines \(/ }),
			);

			await rerender({
				contentMode: "full",
				mode: "hunk",
			});
			await rerender({ contentMode: "hunk" });

			expect(
				screen.queryByRole("button", { name: "Stage Lines (1)" }),
			).toBeNull();
			expect(screen.getByRole("button", { name: "Stage Hunk" })).toBeEnabled();
		});

		it("stages the original line index and fingerprint after expansion", async () => {
			openFolded(async () => full);
			await unfoldAbove();
			await pressLine("const x = 2;");

			await fireEvent.click(
				screen.getByRole("button", { name: "Stage Lines (1)" }),
			);

			expect(host.sent("stage_lines")).toContainEqual(
				expect.objectContaining({
					hunk: { old_start: 3, fingerprint: "main" },
					lineIndices: [2],
				}),
			);
		});

		it("keeps context from a different revision out of the view", async () => {
			openFolded(async () => ({ ...full, new_id: anObjectId("different") }));

			await unfoldAbove();

			expect(screen.queryByText("first")).toBeNull();
		});
	});
});
