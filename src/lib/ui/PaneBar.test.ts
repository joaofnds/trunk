import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import PaneBar from "./PaneBar.svelte";

const children = createRawSnippet(() => ({
	render: () => "<h2>Reviews</h2>",
}));
const actions = createRawSnippet(() => ({
	render: () => "<button>New</button>",
}));

describe(PaneBar, () => {
	it("draws its actions after its words", () => {
		render(PaneBar, { props: { children, actions } });

		const words = screen.getByRole("heading", { name: "Reviews" });
		const action = screen.getByRole("button", { name: "New" });
		expect(words.compareDocumentPosition(action)).toBe(
			Node.DOCUMENT_POSITION_FOLLOWING,
		);
	});

	it("passes what it does not know to its element", () => {
		render(PaneBar, { props: { children, "data-testid": "reviews" } });

		expect(screen.getByTestId("reviews")).toHaveTextContent("Reviews");
	});
});
