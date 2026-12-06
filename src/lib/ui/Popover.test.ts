import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Popover, { type PopoverVariant } from "./Popover.svelte";

const content = createRawSnippet(() => ({
	render: () => "<p>Fetch all remotes</p>",
}));

function surface(variant?: PopoverVariant): HTMLElement {
	render(Popover, {
		props: {
			variant,
			role: "menu",
			"aria-label": "Pull options",
			children: content,
		},
	});

	return screen.getByRole("menu", { name: "Pull options" });
}

describe("Popover", () => {
	it("holds what it is given", () => {
		expect(surface()).toHaveTextContent("Fetch all remotes");
	});

	it.each([undefined, "menu", "panel"] as const)(
		"floats on the raised surface, framed and shadowed as everything that opens over the app, as variant %s",
		(variant) => {
			expect(surface(variant)).toHaveClass(
				"bg-surface-raised",
				"border",
				"border-border",
				"rounded",
				"shadow-lg",
			);
		},
	);

	it("insets a menu's items from its top and bottom edges only, so they run to its sides", () => {
		const menu = surface("menu");

		expect(menu).toHaveClass("py-1");
		expect(menu.className).not.toMatch(/\bp[xl]?-/);
	});

	it("pads a panel all round and stacks what it holds", () => {
		expect(surface("panel")).toHaveClass("p-4", "flex", "flex-col", "gap-3");
	});
});
