import { describe, expect, it } from "vitest";
import { showChevron } from "../../__tests__/helpers/ui/shown-chevron.js";
import FoldChevron from "./FoldChevron.svelte";

describe(FoldChevron, () => {
	it("points right while its fold is closed", () => {
		expect(showChevron(false)).toHaveClass("lucide-chevron-right");
	});

	it("points down while its fold is open", () => {
		expect(showChevron(true)).toHaveClass("lucide-chevron-down");
	});

	it.each([false, true])(
		"draws at the 12px a fold leads with when open is %s",
		(open) => {
			expect(showChevron(open)).toHaveAttribute("width", "12");
		},
	);

	it("is decoration, since the fold's own control says whether it is open", () => {
		expect(showChevron(true)).toHaveAttribute("aria-hidden", "true");
	});
});
