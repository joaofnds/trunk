import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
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

	it.each([undefined, "menu", "panel", "bar"] as const)(
		"sits on the raised surface, as variant %s",
		(variant) => {
			expect(surface(variant)).toHaveClass("bg-surface-raised");
		},
	);

	it.each([undefined, "menu", "panel"] as const)(
		"casts the large shadow of everything that opens over the app, as variant %s",
		(variant) => {
			expect(surface(variant)).toHaveClass("shadow-lg");
		},
	);

	it("casts the medium shadow as a bar, since it floats on the content it acts on", () => {
		const bar = surface("bar");

		expect(bar).toHaveClass("shadow-md");
		expect(bar).not.toHaveClass("shadow-lg");
	});

	describe("as the frame of a field it holds", () => {
		const field = createRawSnippet(() => ({
			render: () => '<input aria-label="Find" />',
		}));

		beforeEach(() => {
			document.documentElement.style.setProperty(
				"--color-border-control",
				"rgb(4, 5, 6)",
			);
		});

		afterEach(() => {
			document.documentElement.style.removeProperty("--color-border-control");
		});

		function bar(): HTMLElement {
			render(Popover, {
				props: {
					variant: "bar",
					role: "search",
					"aria-label": "Find in file",
					children: field,
				},
			});

			return screen.getByRole("search", { name: "Find in file" });
		}

		it("steps its edge up to a control's while the field has the focus", () => {
			const frame = bar();

			screen.getByRole("textbox", { name: "Find" }).focus();

			expect(getComputedStyle(frame).borderColor).toBe("rgb(4, 5, 6)");
		});

		it("rests its edge while the field does not have the focus", () => {
			expect(getComputedStyle(bar()).borderColor).not.toBe("rgb(4, 5, 6)");
		});
	});
});
