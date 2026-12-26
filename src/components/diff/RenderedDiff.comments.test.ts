import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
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
import { draftOnDocument } from "../../__tests__/helpers/diff/rendered-draft.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import RenderedDiff from "./RenderedDiff.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(RenderedDiff, () => {
	describe("with a comment being written", () => {
		const twoRemovals = aDocument(
			aRemoval("First removed block", { first: 2, last: 3, anchor: 0 }),
			aRemoval("Next removed block", { first: 5, anchor: 0 }),
		);

		it("holds the draft under the removed block its old lines are in", async () => {
			const { container } = await showRendered(host, twoRemovals, {
				layoutMode: "split",
				composer: draftOnDocument("Old", 2, 4),
			});

			expect(container).toHaveTextContent(
				/First removed block.*Draft in block.*Next removed block/,
			);
		});

		it("says a side is missing once though the draft cuts the columns", async () => {
			await showRendered(host, twoRemovals, {
				layoutMode: "split",
				composer: draftOnDocument("Old", 2, 4),
			});

			expect(screen.getAllByText("Not present at this revision")).toHaveLength(
				1,
			);
		});

		it("holds the draft in the footer for new lines no block is on", async () => {
			const { container } = await showRendered(host, twoRemovals, {
				layoutMode: "split",
				composer: draftOnDocument("New", 2, 4),
			});

			expect(container).toHaveTextContent(
				/First removed block.*Next removed block.*Draft in footer/,
			);
		});

		it("holds the draft in the footer while its block is folded away", async () => {
			const { container } = await showRendered(
				host,
				{
					...aDocument(
						anAddition("New block", 1),
						aParagraph("Hidden block", 9),
					),
					changedLines: [1],
				},
				{ contentMode: "hunk", composer: draftOnDocument("New", 9, 9) },
			);

			expect(container).toHaveTextContent(/^New block\s*Draft in footer$/);
		});

		it("holds the draft under the block an old line was deleted from", async () => {
			const list = {
				...aChange("", 1),
				beforeHtml: aMarkup("<ul><li>kept</li><li>deleted</li></ul>"),
				afterHtml: aMarkup("<ul><li>kept</li></ul>"),
				beforeSpan: [1, 2] as [number, number],
			};

			const { container } = await showRendered(host, aDocument(list), {
				composer: draftOnDocument("Old", 2, 2),
			});

			expect(container).toHaveTextContent(/deleted.*Draft in block/);
		});
	});
});
