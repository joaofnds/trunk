import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Disclosure from "./Disclosure.svelte";

const more = createRawSnippet(() => ({
	render: () => "<p>The fine print</p>",
}));

function disclosure(): HTMLElement {
	return screen.getByText("The fine print").closest("details") as HTMLElement;
}

describe("Disclosure", () => {
	it("keeps what it holds folded under its label", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(disclosure()).not.toHaveAttribute("open");
	});

	it("unfolds what it holds when its label is pressed", async () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		await fireEvent.click(screen.getByText("About sharing"));

		expect(disclosure()).toHaveAttribute("open");
	});

	it("sets what it holds in the muted callout step", () => {
		render(Disclosure, { props: { label: "About sharing", children: more } });

		expect(disclosure()).toHaveClass("text-callout", "text-text-muted");
	});
});
