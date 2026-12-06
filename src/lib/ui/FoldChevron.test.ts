import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import FoldChevron from "./FoldChevron.svelte";

function chevron(open: boolean): SVGElement {
	const { container } = render(FoldChevron, { props: { open } });

	return container.querySelector("svg") as SVGElement;
}

describe("FoldChevron", () => {
	it("points right while its fold is closed", () => {
		expect(chevron(false)).toHaveClass("lucide-chevron-right");
	});

	it("points down while its fold is open", () => {
		expect(chevron(true)).toHaveClass("lucide-chevron-down");
	});

	it.each([false, true])(
		"draws at the 12px a fold leads with when open is %s",
		(open) => {
			expect(chevron(open)).toHaveAttribute("width", "12");
		},
	);

	it("is decoration, since the fold's own control says whether it is open", () => {
		expect(chevron(true)).toHaveAttribute("aria-hidden", "true");
	});
});
