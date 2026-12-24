import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import { loadWith } from "../../__tests__/helpers/diff-load.js";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { DiffReader } from "../../__tests__/helpers/diff-reader.js";
import { fortyHunks, numberedHunk } from "../../__tests__/helpers/long-diff.js";
import { atTop } from "../../lib/diff/diff-reading-place.svelte.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff/diff-row-heights.js";
import DiffViewer from "./DiffViewer.svelte";

const HEADER = FIXED_ROW_HEIGHTS.hunkHeader;
const LINE = 18;

// The two content modes read different hunks, so one line sits at a different
// height in each.
describe(DiffViewer, () => {
	const hunks = fortyHunks(1);
	const wholeFile = changedFile([numberedHunk(1, 4000)], "big.txt");
	const line3003InHunks = 31 * HEADER + (30 * 5 + 2) * LINE;
	const line3003InFile = 3002 * LINE;

	describe("when the view of a file changes", () => {
		it("keeps the line at the top when hunks go side by side", async () => {
			const reader = await DiffReader.open({ fileDiffs: [hunks] });
			await reader.scrollTo(line3003InHunks);

			await reader.prefer({ layoutMode: "split" });

			expect(reader.top).toBe(line3003InHunks);
			expect(screen.getAllByText("line 3003")).not.toHaveLength(0);
		});

		it("keeps the line at the top when the whole file goes side by side", async () => {
			const reader = await DiffReader.open({
				contentMode: "full",
				fileDiffs: [wholeFile],
			});
			await reader.scrollTo(line3003InFile);

			await reader.prefer({ layoutMode: "split" });

			expect(reader.top).toBe(line3003InFile);
			expect(screen.getAllByText("line 3003")).not.toHaveLength(0);
		});

		// The side-by-side view takes the content mode itself, so it sees the new
		// mode one render before the stale payload unmounts it.
		it.each(["inline", "split"] as const)(
			"keeps the line at the top when %s hunks give way to the whole file",
			async (layoutMode) => {
				const reader = await DiffReader.open({
					preferences: preferencesWith({ layoutMode }),
					fileDiffs: [hunks],
				});
				await reader.scrollTo(line3003InHunks);

				await reader.given({
					contentMode: "full",
					load: loadWith({ payloadStale: true }),
				});
				await reader.given({ load: loadWith({}), fileDiffs: [wholeFile] });

				expect(reader.top).toBe(line3003InFile);
				expect(screen.getAllByText("line 3003")).not.toHaveLength(0);
			},
		);

		it("opens hunks at their last line when reading past the last change", async () => {
			const changes = changedFile(
				[numberedHunk(97, 103), numberedHunk(197, 203), numberedHunk(297, 303)],
				"big.txt",
			);
			const reader = await DiffReader.open({
				contentMode: "full",
				fileDiffs: [wholeFile],
			});
			await reader.scrollTo(349 * LINE);

			await reader.given({ contentMode: "hunk", fileDiffs: [changes] });

			expect(reader.top).toBe(3 * HEADER + 20 * LINE);
		});
	});

	it("stays in place when the file's diff is read again", async () => {
		const reader = await DiffReader.open({ fileDiffs: [hunks] });
		const { viewport } = reader;
		await reader.scrollTo(2_400);

		await reader.given({ load: loadWith({ loading: true }) });
		await reader.given({ load: loadWith({}), fileDiffs: [{ ...hunks }] });

		expect(reader.viewport).toBe(viewport);
		expect(reader.top).toBe(2_400);
	});

	describe("when another diff opens", () => {
		it("opens the same file in another commit at its top", async () => {
			const reader = await DiffReader.open({
				diffKind: "commit",
				subject: "aaaa",
				fileDiffs: [hunks],
			});
			await reader.scrollTo(line3003InHunks);

			await reader.given({
				subject: "bbbb",
				load: loadWith({ payloadStale: true }),
			});
			await reader.given({
				load: loadWith({}),
				preferences: preferencesWith({ layoutMode: "split" }),
			});

			expect(screen.getAllByText("line 1")).not.toHaveLength(0);
			expect(screen.queryAllByText("line 3003")).toHaveLength(0);
		});

		it("opens at the line it is asked to open at", async () => {
			const reader = await DiffReader.open({
				diffKind: "commit",
				subject: "aaaa",
				fileDiffs: [hunks],
			});

			await reader.given({
				subject: "bbbb",
				openAt: {
					...atTop(),
					line: { path: hunks.path, oldLine: null, newLine: 3003 },
				},
			});

			expect(reader.top).toBe(line3003InHunks);
			expect(screen.getAllByText("line 3003")).not.toHaveLength(0);
		});

		it("opens each file at its top, one already read included", async () => {
			const alpha = {
				subject: "alpha.txt",
				selectedPath: "alpha.txt",
				fileDiffs: [{ ...hunks, path: "alpha.txt" }],
			};
			const beta = {
				subject: "beta.txt",
				selectedPath: "beta.txt",
				fileDiffs: [{ ...hunks, path: "beta.txt" }],
			};
			const reader = await DiffReader.open({ diffKind: "commit", ...beta });
			await reader.scrollTo(4_800);

			await reader.given(alpha);
			const alphaTop = reader.top;
			await reader.scrollTo(2_400);
			await reader.given(beta);

			expect([alphaTop, reader.top]).toEqual([0, 0]);
		});
	});
});
