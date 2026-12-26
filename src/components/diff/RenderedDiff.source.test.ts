import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	aChange,
	anAddition,
	aParagraph,
	aRemoval,
} from "../../__tests__/helpers/diff/markdown-rows.js";
import {
	aDocument,
	mountRendered,
	showRendered,
} from "../../__tests__/helpers/diff/rendered-diff.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { BlockSource } from "../../lib/markdown.js";
import RenderedDiff from "./RenderedDiff.svelte";

const edited = {
	...aChange("new prose", 5, 6),
	beforeHtml: aMarkup("old prose"),
	beforeSpan: [8, 10] as [number, number],
};
const merged = {
	...aChange("the slow fox", 8),
	beforeHtml: aMarkup("the quick fox"),
	mergedHtml: aMarkup("the <del>quick</del> <ins>slow</ins> fox"),
	beforeSpan: [12, 12] as [number, number],
};
const document = aDocument(
	aParagraph("kept prose", 1, 2),
	aRemoval("gone prose", { first: 4, last: 6, anchor: 3 }),
	edited,
	merged,
	anAddition("added prose", 10, 11),
);

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(RenderedDiff, () => {
	describe("the lines a block asks for actions on", () => {
		async function sourcesOf(
			text: string | RegExp,
			layoutMode: "inline" | "split",
		) {
			const asked: BlockSource[] = [];
			await showRendered(host, document, {
				layoutMode,
				onblockcontextmenu: (_event, source) => asked.push(source),
			});

			for (const copy of screen.getAllByText(text)) {
				await fireEvent.contextMenu(copy);
			}

			return asked;
		}

		it.each([
			{
				copy: "an unchanged block",
				text: "kept prose",
				source: { side: "new", first: 1, last: 2 },
			},
			{
				copy: "a removed block",
				text: "gone prose",
				source: { side: "old", first: 4, last: 6 },
			},
			{
				copy: "an added block",
				text: "added prose",
				source: { side: "new", first: 10, last: 11 },
			},
			{
				copy: "a changed block as it was",
				text: "old prose",
				source: { side: "old", first: 8, last: 10 },
			},
			{
				copy: "a changed block as it is",
				text: "new prose",
				source: { side: "new", first: 5, last: 6 },
			},
			{
				copy: "a changed block merged into one copy",
				text: "quick",
				source: { side: "new", first: 8, last: 8 },
			},
		])("are the ones of $copy", async ({ text, source }) => {
			expect(await sourcesOf(text, "inline")).toEqual([source]);
		});

		it.each([
			{
				copy: "a removed block",
				text: "gone prose",
				source: { side: "old", first: 4, last: 6 },
			},
			{
				copy: "an added block",
				text: "added prose",
				source: { side: "new", first: 10, last: 11 },
			},
			{
				copy: "the left copy of a changed block",
				text: "the quick fox",
				source: { side: "old", first: 12, last: 12 },
			},
			{
				copy: "the right copy of a changed block",
				text: "the slow fox",
				source: { side: "new", first: 8, last: 8 },
			},
		])("are the ones of $copy side by side", async ({ text, source }) => {
			expect(await sourcesOf(text, "split")).toEqual([source]);
		});

		it("are the ones after the change for either copy of an unchanged block side by side", async () => {
			expect(await sourcesOf("kept prose", "split")).toEqual([
				{ side: "new", first: 1, last: 2 },
				{ side: "new", first: 1, last: 2 },
			]);
		});

		it("follow a block whose lines moved when the document was read again", async () => {
			const asked: BlockSource[] = [];
			host.seedResponse(
				"render_markdown_diff",
				aDocument(aParagraph("kept prose", 1, 2)),
			);
			const props = mountRendered({
				onblockcontextmenu: (_event, source) => asked.push(source),
			});
			await screen.findByText("kept prose");
			host.seedResponse(
				"render_markdown_diff",
				aDocument(aParagraph("kept prose", 5, 6), anAddition("added below", 7)),
			);
			props.refreshToken = 1;
			await screen.findByText("added below");

			await fireEvent.contextMenu(screen.getByText("kept prose"));

			expect(asked).toEqual([{ side: "new", first: 5, last: 6 }]);
		});
	});
});
