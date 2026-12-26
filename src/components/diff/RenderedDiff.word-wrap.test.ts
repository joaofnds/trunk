import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aParagraph } from "../../__tests__/helpers/diff/markdown-rows.js";
import {
	aDocument,
	showRendered,
} from "../../__tests__/helpers/diff/rendered-diff.js";
import { RENDERED_DIFF } from "../../__tests__/helpers/diff-parts.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import RenderedDiff from "./RenderedDiff.svelte";

const document = aDocument(aParagraph("long line", 1));

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

/** jsdom lays nothing out, so the width is read off the utilities. */
describe(RenderedDiff, () => {
	it("holds a wrapped document to the width of the panel", async () => {
		const { container } = await showRendered(host, document, {
			wordWrap: true,
		});

		expect(container.querySelector(RENDERED_DIFF)).toHaveClass("wrap");
		expect(screen.getByTestId("rendered-content")).toHaveClass("w-full");
	});

	it("widens an unwrapped document to its longest line", async () => {
		const { container } = await showRendered(host, document, {
			wordWrap: false,
		});

		expect(container.querySelector(RENDERED_DIFF)).not.toHaveClass("wrap");
		expect(screen.getByTestId("rendered-content")).toHaveClass(
			"w-max",
			"min-w-full",
		);
	});

	it("widens each column of its own inside the panel side by side", async () => {
		await showRendered(host, document, {
			layoutMode: "split",
			wordWrap: false,
		});

		const [before, after] = screen
			.getAllByTestId("rendered-column")
			.map((column) => column.firstElementChild);
		expect(screen.getByTestId("rendered-content")).toHaveClass("w-full");
		expect(before).toHaveClass("w-max", "min-w-full");
		expect(after).toHaveClass("w-max", "min-w-full");
	});
});
