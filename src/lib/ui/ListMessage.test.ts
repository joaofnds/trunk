import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import ListMessage from "./ListMessage.svelte";

const children = createRawSnippet(() => ({
	render: () => "<span>No matches</span>",
}));

describe(ListMessage, () => {
	it("says its sentence in the status region it had while it was silent", async () => {
		const view = render(ListMessage, { props: { children: undefined } });
		const region = screen.getByRole("status");
		expect(region).toBeEmptyDOMElement();

		await view.rerender({ children });

		expect(screen.getByRole("status")).toBe(region);
		expect(region).toHaveTextContent("No matches");
	});

	it("takes no room while it is silent", () => {
		render(ListMessage, { props: { children: undefined } });

		expect(screen.getByRole("status")).toHaveClass("sr-only");
	});

	it("carries the id a field describes itself by", () => {
		render(ListMessage, { props: { id: "found", children } });

		expect(screen.getByRole("status")).toHaveAttribute("id", "found");
	});
});
