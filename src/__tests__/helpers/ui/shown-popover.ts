import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import type { PopoverVariant } from "../../../lib/ui/Popover.svelte";
import Popover from "../../../lib/ui/Popover.svelte";

const content = createRawSnippet(() => ({
	render: () => "<p>Fetch all remotes</p>",
}));

export function showMenuPopover(variant?: PopoverVariant): HTMLElement {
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

const field = createRawSnippet(() => ({
	render: () => '<input aria-label="Find" />',
}));

export function showBarPopover(): HTMLElement {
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
