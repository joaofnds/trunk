import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import {
	drawnBlocks,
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
import RenderedDiff from "./RenderedDiff.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(RenderedDiff, () => {
	describe("in one column", () => {
		it("marks the changed words inside one copy of the block", async () => {
			const merged = {
				...aChange("the slow fox", 1),
				mergedHtml: aMarkup(
					'the <del class="md-word-delete">quick</del><ins class="md-word-add">slow</ins> fox',
				),
			};

			const { container } = await showRendered(host, aDocument(merged));

			expect(drawnBlocks(container)).toEqual(["  the [-quick-]{+slow+} fox"]);
		});

		it("says where a changed link led and where it leads", async () => {
			const merged = {
				...aChange("guide", 1),
				mergedHtml: aMarkup(
					'<del class="md-word-delete"><a href="old.md">guide</a></del> <ins class="md-word-add"><a href="new.md">guide</a></ins>',
				),
			};

			const { container } = await showRendered(host, aDocument(merged));

			expect(screen.getAllByRole("link", { name: "guide" })).toEqual([
				getByTooltip(container, "old.md"),
				getByTooltip(container, "new.md"),
			]);
		});

		it("draws a changed block nothing merged as it was over as it is", async () => {
			const { container } = await showRendered(
				host,
				aDocument(aChange("let x = 2;", 1)),
			);

			expect(drawnBlocks(container)).toEqual([
				"- let x = 2; before",
				"+ let x = 2;",
			]);
		});

		it("draws the blocks in the order of the document", async () => {
			const { container } = await showRendered(
				host,
				aDocument(
					aParagraph("intro", 1),
					aRemoval("gone", { first: 3, anchor: 1 }),
					anAddition("fresh", 3),
				),
			);

			expect(drawnBlocks(container)).toEqual(["  intro", "- gone", "+ fresh"]);
		});

		it("washes the whole of a changed block", async () => {
			const { container } = await showRendered(
				host,
				aDocument(aChange("fence", 1)),
			);

			expect(washedBlocks(container)).toEqual(["- fence before", "+ fence"]);
		});

		it("leaves the wash off a changed block that tints the items that changed", async () => {
			const { container } = await showRendered(
				host,
				aDocument({ ...aChange("list", 1), hasTints: true }),
			);

			expect(drawnBlocks(container)).toEqual(["- list before", "+ list"]);
			expect(washedBlocks(container)).toEqual([]);
		});
	});
});
