import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	drawnColumns,
	washedBlocks,
} from "../../__tests__/helpers/diff/drawn-blocks.js";
import {
	aChange,
	anAddition,
	aParagraph,
	aRemoval,
} from "../../__tests__/helpers/diff/markdown-rows.js";
import {
	aDocument,
	showRendered,
} from "../../__tests__/helpers/diff/rendered-diff.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { MarkdownDiff } from "../../lib/command-replies.js";
import RenderedDiff from "./RenderedDiff.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

function showSideBySide(document: MarkdownDiff) {
	return showRendered(host, document, { layoutMode: "split" });
}

describe(RenderedDiff, () => {
	describe("side by side", () => {
		it("levels each block with its counterpart in one pair of columns", async () => {
			const { container } = await showSideBySide(
				aDocument(
					aParagraph("same", 1),
					anAddition("addition", 3),
					aRemoval("deletion", { first: 3, anchor: 3 }),
					aChange("edit", 5),
				),
			);

			expect(drawnColumns(container)).toEqual([
				[
					["  same", null, "- deletion", "- edit before"],
					["  same", "+ addition", null, "+ edit"],
				],
			]);
		});

		it("draws both copies of a block whose words merged", async () => {
			const merged = {
				...aChange("new", 1),
				mergedHtml: aMarkup("merged copy"),
			};

			const { container } = await showSideBySide(aDocument(merged));

			expect(drawnColumns(container)).toEqual([[["- new before"], ["+ new"]]]);
		});

		it("washes the whole of a changed block", async () => {
			const { container } = await showSideBySide(
				aDocument(aChange("fence", 1)),
			);

			expect(washedBlocks(container)).toEqual(["- fence before", "+ fence"]);
		});

		it("leaves the wash off a changed block that tints the items that changed", async () => {
			const { container } = await showSideBySide(
				aDocument({ ...aChange("list", 1), hasTints: true }),
			);

			expect(drawnColumns(container)).toEqual([
				[["- list before"], ["+ list"]],
			]);
			expect(washedBlocks(container)).toEqual([]);
		});

		it("says an added file is missing before, once for all its blocks", async () => {
			const { container } = await showSideBySide(
				aDocument(anAddition("Hello", 1), anAddition("body", 3)),
			);

			expect(drawnColumns(container)).toEqual([[[], ["+ Hello", "+ body"]]]);
			expect(
				screen.getByText("Not present at this revision"),
			).toBeInTheDocument();
		});

		it("says a deleted file is missing after", async () => {
			const { container } = await showSideBySide(
				aDocument(aRemoval("Bye", { first: 1, anchor: 0 })),
			);

			expect(drawnColumns(container)).toEqual([[["- Bye"], []]]);
			expect(
				screen.getByText("Not present at this revision"),
			).toBeInTheDocument();
		});
	});
});
