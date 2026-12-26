import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import {
	chevronOf,
	finePrint,
	finePrintSummary,
	turnOf,
} from "../../__tests__/helpers/ui/fine-print.js";
import NestedDisclosure from "../../__tests__/helpers/ui/nested-disclosure-harness.svelte";
import Disclosure from "./Disclosure.svelte";

const more = createRawSnippet(() => ({
	render: () => "<p>The fine print</p>",
}));

describe(Disclosure, () => {
	it("keeps what it holds folded under its label", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(finePrint()).not.toHaveAttribute("open");
	});

	it("unfolds what it holds when its label is pressed", async () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		await fireEvent.click(screen.getByText("About sharing"));

		expect(finePrint()).toHaveAttribute("open");
	});

	it("leads its label with the app's chevron in place of the platform's triangle", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		const glyph = finePrintSummary().firstElementChild?.querySelector("svg");

		expect(finePrintSummary()).toHaveClass("list-none");
		expect(finePrintSummary().firstElementChild).toHaveAttribute(
			"aria-hidden",
			"true",
		);
		expect(glyph).toHaveClass("lucide-chevron-right");
		expect(glyph).toHaveAttribute("width", "12");
	});

	it("turns its chevron a quarter while it is open", async () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		await fireEvent.click(screen.getByText("About sharing"));

		expect(turnOf(chevronOf("About sharing"))).toBe("rotate(90deg)");
	});

	it("points its chevron along the label while it is folded", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(turnOf(chevronOf("About sharing"))).not.toBe("rotate(90deg)");
	});

	it("leaves the chevron of a fold it holds pointing along, while that fold stays folded", async () => {
		render(NestedDisclosure);

		await fireEvent.click(screen.getByText("Outer"));

		expect(turnOf(chevronOf("Inner"))).not.toBe("rotate(90deg)");
	});

	it("turns its chevron over the fast duration, at once where reduced motion is preferred", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(chevronOf("About sharing")).toHaveClass(
			"transition-transform",
			"motion-reduce:transition-none",
		);
	});
});
