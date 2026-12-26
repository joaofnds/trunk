import { within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { textOf } from "../../__tests__/helpers/shown-text.js";
import { tabNamed } from "../../__tests__/helpers/tab-strip-parts.js";
import {
	aTab,
	ShownTabStrip,
} from "../../__tests__/helpers/tabs/shown-tab-strip.js";
import TabBar from "./TabBar.svelte";

const atlas = aTab("atlas on delta", {
	repoPath: "tailnet://delta/home/me/atlas",
});
const ATLAS = /^atlas on delta/;

function glyphShown() {
	const glyph = within(tabNamed(ATLAS)).getByText("delta").querySelector("svg");
	return {
		icon: glyph?.getAttribute("class") ?? "",
		tone: glyph?.closest("span")?.className ?? "",
	};
}

describe(TabBar, () => {
	describe("with a repository on another machine", () => {
		it("reads as the folder's name, then its machine", async () => {
			await ShownTabStrip.show({ tabs: [atlas] });

			const machine = within(tabNamed(ATLAS)).getByText("delta");

			expect(textOf(tabNamed(ATLAS))).toBe("atlas delta");
			expect(machine).toHaveClass("text-text-muted");
		});

		it("is named for its folder on its machine", async () => {
			await ShownTabStrip.show({ tabs: [atlas] });

			expect(tabNamed(ATLAS)).toHaveAccessibleName("atlas on delta");
		});

		it("leads the machine with the Monitor glyph, hidden from assistive tech", async () => {
			await ShownTabStrip.show({ tabs: [atlas] });

			const glyph = within(tabNamed(ATLAS))
				.getByText("delta")
				.querySelector("svg");

			expect(glyph).toHaveClass("lucide-monitor");
			expect(glyph).toHaveAttribute("aria-hidden", "true");
		});

		it("draws the glyph in the machine's muted color while connected", async () => {
			await ShownTabStrip.show({ tabs: [atlas] });

			expect(glyphShown().tone).not.toMatch(/text-(warning|danger|accent)/);
		});

		it("paints the glyph yellow, and says so, while Trunk tries again by itself", async () => {
			const strip = await ShownTabStrip.show({ tabs: [atlas] });

			strip.lose("delta");

			expect(glyphShown()).toEqual({
				icon: expect.stringContaining("lucide-monitor"),
				tone: expect.stringContaining("text-warning"),
			});
			expect(tabNamed(ATLAS)).toHaveAccessibleName(
				"atlas on delta, Not connected to delta.",
			);
			expect(tabNamed(ATLAS)).toHaveAttribute(
				"data-tooltip",
				"tailnet://delta/home/me/atlas\nNot connected to delta. Trunk tries again by itself.",
			);
		});

		it("paints the glyph red, and says so, while it needs a change first", async () => {
			const strip = await ShownTabStrip.show({ tabs: [atlas] });

			strip.lose("delta", { needsAChange: true });

			expect(glyphShown().tone).toContain("text-danger");
			expect(tabNamed(ATLAS)).toHaveAttribute(
				"data-tooltip",
				"tailnet://delta/home/me/atlas\nNot connected to delta. Trunk keeps trying, but this needs a change on delta or in Tailscale first.",
			);
		});

		it("turns the spinner in the glyph's place while a try asked for runs", async () => {
			const strip = await ShownTabStrip.show({ tabs: [atlas] });
			strip.lose("delta");

			strip.retry("delta");

			expect(glyphShown()).toEqual({
				icon: expect.stringMatching(/lucide-loader-circle.*animate-spin/),
				tone: expect.stringContaining("text-accent"),
			});
			expect(tabNamed(ATLAS)).toHaveAccessibleName(
				"atlas on delta, Connecting to delta…",
			);
		});

		it("says so in the name of a tab that shares its folder's name", async () => {
			const strip = await ShownTabStrip.show({
				tabs: [
					atlas,
					{ ...atlas, id: "other", repoPath: "tailnet://delta/srv/atlas" },
				],
			});

			strip.lose("delta");

			expect(tabNamed(/home\/me/)).toHaveAccessibleName(
				"atlas on delta, tailnet://delta/home/me/atlas, Not connected to delta.",
			);
		});
	});
});
