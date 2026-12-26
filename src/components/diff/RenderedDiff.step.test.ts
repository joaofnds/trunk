import { screen } from "@testing-library/svelte";
import { tick } from "svelte";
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
import {
	RENDERED_BLOCK,
	RENDERED_DIFF,
} from "../../__tests__/helpers/diff-parts.js";
import { setLayout, stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import RenderedDiff from "./RenderedDiff.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	stubLayout();
});

function blockOf(text: string): Element {
	const block = screen.getByText(text).closest(RENDERED_BLOCK);
	if (!block) throw new Error(`no block reads "${text}"`);

	return block;
}

describe(RenderedDiff, () => {
	describe("step", () => {
		it("scrolls to the old copy of the next change and lights it", async () => {
			const { component, container } = await showRendered(
				host,
				aDocument(
					anAddition("passed", 1),
					aParagraph("between", 3),
					aChange("block", 5),
				),
			);
			const viewport = container.querySelector(RENDERED_DIFF) as Element;
			viewport.scrollTop = 30;
			setLayout(blockOf("passed"), { top: -30, height: 40 });
			setLayout(blockOf("between"), { top: 10, height: 40 });
			setLayout(blockOf("block before"), { top: 50, height: 40 });
			setLayout(blockOf("block"), { top: 90, height: 40 });

			component.step(1);
			await tick();

			expect(viewport.scrollTop).toBe(80);
			expect(blockOf("block before")).toHaveAttribute("data-lit");
			expect(blockOf("block")).not.toHaveAttribute("data-lit");
		});

		it("goes to an addition above a deletion side by side", async () => {
			const { component } = await showRendered(
				host,
				aDocument(
					anAddition("addition", 1),
					aRemoval("deletion", { first: 3, anchor: 1 }),
				),
				{ layoutMode: "split" },
			);
			setLayout(blockOf("addition"), { top: 40, height: 40 });
			setLayout(blockOf("deletion"), { top: 80, height: 40 });

			component.step(1);
			await tick();

			expect(blockOf("addition")).toHaveAttribute("data-lit");
		});
	});
});
