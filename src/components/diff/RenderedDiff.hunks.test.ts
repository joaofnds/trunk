import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	drawnBlocks,
	drawnColumns,
} from "../../__tests__/helpers/diff/drawn-blocks.js";
import {
	aChange,
	aParagraph,
} from "../../__tests__/helpers/diff/markdown-rows.js";
import {
	aDocument,
	renderedDiffProps,
	showRendered,
	showRenderedHunks,
} from "../../__tests__/helpers/diff/rendered-diff.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { MarkdownDiff } from "../../lib/command-replies.js";
import RenderedDiff from "./RenderedDiff.svelte";

const WHITESPACE_ONLY =
	"Only whitespace changed, which the rendered view does not show";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(RenderedDiff, () => {
	describe("showing only the changes", () => {
		const farApart: MarkdownDiff = {
			...aDocument(
				aChange("top", 1),
				...[2, 3, 4, 5, 6, 7].map((line) => aParagraph(`line ${line}`, line)),
				aChange("bottom", 8),
			),
			changedLines: [1, 8],
		};

		it("counts the lines it hides between two changes", async () => {
			const { container } = await showRendered(host, farApart, {
				contentMode: "hunk",
				contextLines: 2,
			});

			expect(drawnBlocks(container)).toEqual([
				"- top before",
				"+ top",
				"  line 2",
				"  line 3",
				"  line 6",
				"  line 7",
				"- bottom before",
				"+ bottom",
			]);
			expect(screen.getByText("2 lines hidden")).toBeInTheDocument();
		});

		it("cuts both columns at the lines it hides", async () => {
			const { container } = await showRendered(host, farApart, {
				layoutMode: "split",
				contentMode: "hunk",
				contextLines: 1,
			});

			expect(drawnColumns(container)).toEqual([
				[
					["- top before", "  line 2"],
					["+ top", "  line 2"],
				],
				[
					["  line 7", "- bottom before"],
					["  line 7", "+ bottom"],
				],
			]);
			expect(screen.getByText("4 lines hidden")).toBeInTheDocument();
		});

		describe("inside a long list", () => {
			const list = {
				...aChange("whole list", 1, 4),
				mergedHtml: aMarkup("whole list merged"),
				hunkMergedHtml: aMarkup("folded list merged"),
				hunkBeforeHtml: aMarkup("folded list before"),
				hunkAfterHtml: aMarkup("folded list"),
			};

			it("draws the copy that folds the unchanged items away", async () => {
				const { container } = await showRenderedHunks(host, aDocument(list));

				expect(drawnBlocks(container)).toEqual(["  folded list merged"]);
			});

			it("draws the folded copy in both columns", async () => {
				const { container } = await showRenderedHunks(
					host,
					aDocument(list),
					"split",
				);

				expect(drawnColumns(container)).toEqual([
					[["- folded list before"], ["+ folded list"]],
				]);
			});

			it("draws the whole list once the whole file is asked for", async () => {
				const { container, rerender } = await showRenderedHunks(
					host,
					aDocument(list),
				);

				await rerender(renderedDiffProps({ contentMode: "full" }));

				expect(drawnBlocks(container)).toEqual(["  whole list merged"]);
			});
		});

		describe("when nothing changed", () => {
			const unchanged = aDocument(
				aParagraph("alpha", 1),
				aParagraph("beta", 30),
			);

			const onlyWhitespace = { ...unchanged, whitespaceOnly: true };

			it("says so over the whole document", async () => {
				const { container } = await showRenderedHunks(host, unchanged);

				expect(container).toHaveTextContent(
					/^No lines changed\s*alpha\s*beta$/,
				);
			});

			it("says so when only whitespace did", async () => {
				await showRenderedHunks(host, onlyWhitespace);

				expect(screen.getByText(WHITESPACE_ONLY)).toBeVisible();
			});

			it("leaves whitespace to a notice that counts what is hidden", async () => {
				await showRendered(host, onlyWhitespace, {
					contentMode: "hunk",
					whitespaceHidden: true,
				});

				expect(screen.queryByText(WHITESPACE_ONLY)).toBeNull();
			});

			it("keeps saying so while the document scrolls", async () => {
				await showRenderedHunks(host, unchanged);

				expect(screen.getByTestId("rendered-diff")).not.toContainElement(
					screen.getByText("No lines changed"),
				);
			});

			it("says nothing over the whole file", async () => {
				const { container } = await showRendered(host, unchanged);

				expect(container).toHaveTextContent(/^alpha\s*beta$/);
			});
		});
	});

	it.each(["hunk", "full"] as const)(
		"says that a document renders as nothing, showing its %s",
		async (contentMode) => {
			const { container } = await showRendered(host, aDocument(), {
				contentMode,
			});

			expect(container).toHaveTextContent(/^This file has nothing to render$/);
		},
	);

	it("notes under a block that only its lines moved", async () => {
		const { container } = await showRendered(
			host,
			aDocument({
				...aChange("one two", 1, 2),
				mergedHtml: aMarkup("one two"),
				rendersIdentically: true,
			}),
		);

		expect(container).toHaveTextContent(
			/^one two\s*The source changed, but it renders the same$/,
		);
	});
});
