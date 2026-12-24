import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { DiffReader } from "../../__tests__/helpers/diff-reader.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { fortyHunks } from "../../__tests__/helpers/long-diff.js";
import { drawPageIn, isChosen } from "../../__tests__/helpers/page-fonts.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff/diff-row-heights.js";
import DiffViewer from "./DiffViewer.svelte";

const HEADER = FIXED_ROW_HEIGHTS.hunkHeader;
const LINE = 18;

function headerAt(hunk: number, lineHeight: number): number {
	return hunk * (HEADER + 5 * lineHeight);
}

function lineAt(hunk: number, row: number, lineHeight: number): number {
	return headerAt(hunk, lineHeight) + HEADER + row * lineHeight;
}

/** How tall one line is once the content, `unwrapped` high before, has grown by
 *  wrapping its two hundred lines. */
function wrappedLine({ contentHeight }: DiffReader, unwrapped: number): number {
	return LINE + (contentHeight - unwrapped) / 200;
}

describe(DiffViewer, () => {
	// Every line's number has four digits and every line is several times wider
	// than the pane, so wrapping grows each one by the same height.
	const wide = " wide".repeat(80);
	const fileDiffs = [fortyHunks(1001, wide)];

	describe.each(["inline", "split"] as const)(
		"in the %s view",
		(layoutMode) => {
			it("keeps the line at the top when lines wrap", async () => {
				const reader = await DiffReader.open({
					preferences: preferencesWith({ layoutMode }),
					fileDiffs,
				});
				const unwrapped = reader.contentHeight;
				await reader.scrollTo(lineAt(30, 2, LINE));

				await reader.prefer({ layoutMode, wordWrap: true });

				expect(reader.top).toBe(lineAt(30, 2, wrappedLine(reader, unwrapped)));
			});

			it("keeps a hunk's header at the top when lines wrap", async () => {
				const reader = await DiffReader.open({
					preferences: preferencesWith({ layoutMode }),
					fileDiffs,
				});
				const unwrapped = reader.contentHeight;
				await reader.scrollTo(headerAt(30, LINE));

				await reader.prefer({ layoutMode, wordWrap: true });

				expect(reader.top).toBe(headerAt(30, wrappedLine(reader, unwrapped)));
			});

			it("keeps the line at the top when lines stop wrapping", async () => {
				const reader = await DiffReader.open({
					preferences: preferencesWith({ layoutMode }),
					fileDiffs,
				});
				const unwrapped = reader.contentHeight;
				await reader.prefer({ layoutMode, wordWrap: true });
				await reader.scrollTo(lineAt(30, 2, wrappedLine(reader, unwrapped)));

				await reader.prefer({ layoutMode, wordWrap: false });

				expect(reader.top).toBe(lineAt(30, 2, LINE));
				expect(screen.getAllByText(`line 4003${wide}`)).not.toHaveLength(0);
			});

			it("keeps the line at the top when a wider font wraps it again", async () => {
				const reader = await DiffReader.open({
					preferences: preferencesWith({ layoutMode }),
					fileDiffs,
				});
				const unwrapped = reader.contentHeight;
				stubLayout({
					replace: true,
					width: 900,
					height: 600,
					measure: (el) =>
						el.tagName === "SPAN" && isChosen("monospace")
							? { width: 1800 }
							: undefined,
				});
				await reader.prefer({ layoutMode, wordWrap: true });
				const wrapped = wrappedLine(reader, unwrapped);
				await reader.scrollTo(lineAt(30, 2, wrapped));

				await drawPageIn({ monospace: "Wide" });

				expect(wrappedLine(reader, unwrapped)).toBeGreaterThan(wrapped);
				expect(reader.top).toBe(lineAt(30, 2, wrappedLine(reader, unwrapped)));
			});
		},
	);
});
