import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import NestedDisclosure from "../../__tests__/helpers/ui/nested-disclosure-harness.svelte";
import Disclosure from "./Disclosure.svelte";

const more = createRawSnippet(() => ({
	render: () => "<p>The fine print</p>",
}));

function disclosure(): HTMLElement {
	return screen.getByText("The fine print").closest("details") as HTMLElement;
}

function summary(): HTMLElement {
	return disclosure().querySelector("summary") as HTMLElement;
}

function chevronOf(label: string): HTMLElement {
	return screen.getByText(label).previousElementSibling as HTMLElement;
}

function turn(chevron: HTMLElement): string {
	return getComputedStyle(chevron).transform;
}

describe(Disclosure, () => {
	it("keeps what it holds folded under its label", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(disclosure()).not.toHaveAttribute("open");
	});

	it("unfolds what it holds when its label is pressed", async () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		await fireEvent.click(screen.getByText("About sharing"));

		expect(disclosure()).toHaveAttribute("open");
	});

	it("leads its label with the app's chevron in place of the platform's triangle", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		const glyph = summary().firstElementChild?.querySelector("svg");

		expect(summary()).toHaveClass("list-none");
		expect(summary().firstElementChild).toHaveAttribute("aria-hidden", "true");
		expect(glyph).toHaveClass("lucide-chevron-right");
		expect(glyph).toHaveAttribute("width", "12");
	});

	it("turns its chevron a quarter while it is open", async () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		await fireEvent.click(screen.getByText("About sharing"));

		expect(turn(chevronOf("About sharing"))).toBe("rotate(90deg)");
	});

	it("points its chevron along the label while it is folded", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(turn(chevronOf("About sharing"))).not.toBe("rotate(90deg)");
	});

	it("leaves the chevron of a fold it holds pointing along, while that fold stays folded", async () => {
		render(NestedDisclosure);

		await fireEvent.click(screen.getByText("Outer"));

		expect(turn(chevronOf("Inner"))).not.toBe("rotate(90deg)");
	});

	it("turns its chevron over the fast duration, at once where reduced motion is preferred", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(chevronOf("About sharing")).toHaveClass(
			"transition-transform",
			"motion-reduce:transition-none",
		);
	});
});
