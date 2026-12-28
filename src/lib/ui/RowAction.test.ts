import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import RowAction from "./RowAction.svelte";

const glyph = createRawSnippet(() => ({
	render: () => "<svg aria-hidden='true'></svg>",
}));

describe(RowAction, () => {
	it("is a button named by its label that submits nothing", () => {
		render(RowAction, {
			props: { "aria-label": "Hide topic", children: glyph },
		});

		expect(screen.getByRole("button", { name: "Hide topic" })).toHaveAttribute(
			"type",
			"button",
		);
	});

	it("hugs its glyph inside the row's text line when compact", () => {
		render(RowAction, {
			props: { size: "compact", "aria-label": "Stage file", children: glyph },
		});

		expect(screen.getByRole("button")).toHaveClass("leading-none");
	});

	it.each([
		["subtle", "hover:text-text"],
		["muted", "hover:text-text"],
		["text", "hover:text-text-strong"],
	] as const)("brightens the %s tone under the pointer", (tone, hover) => {
		render(RowAction, {
			props: { tone, "aria-label": "Hide topic", children: glyph },
		});

		expect(screen.getByRole("button")).toHaveClass(hover);
	});

	it("turns danger when pointed at or focused in the destructive tone", () => {
		render(RowAction, {
			props: {
				tone: "destructive",
				"aria-label": "Delete comment",
				children: glyph,
			},
		});

		expect(screen.getByRole("button")).toHaveClass(
			"hover:text-danger",
			"focus-visible:text-danger",
		);
	});

	it("says it cannot be pressed while disabled, and greys", () => {
		render(RowAction, {
			props: { disabled: true, "aria-label": "Hide topic", children: glyph },
		});

		const action = screen.getByRole("button");
		expect(action).toBeDisabled();
		expect(action).toHaveClass("text-text-disabled");
	});

	it("can hold the focus while disabled, and ignores a press", async () => {
		const clicks: MouseEvent[] = [];
		render(RowAction, {
			props: {
				disabled: true,
				"aria-label": "Hide topic",
				onclick: (event) => clicks.push(event),
				children: glyph,
			},
		});
		const action = screen.getByRole("button");

		action.focus();
		await fireEvent.click(action);

		expect(action).toHaveFocus();
		expect(clicks).toEqual([]);
	});

	it("keeps its look while busy, with the progress cursor", () => {
		render(RowAction, {
			props: {
				busy: true,
				tone: "success",
				"aria-label": "Stage file",
				children: glyph,
			},
		});

		expect(screen.getByRole("button", { busy: true })).toHaveClass(
			"text-success",
			"cursor-progress",
		);
	});

	it("keeps its look while other work holds it, and greys once that has taken a while", () => {
		render(RowAction, {
			props: {
				held: true,
				tone: "success",
				"aria-label": "Edit reply",
				children: glyph,
			},
		});

		const action = screen.getByRole("button");
		expect(action).toBeDisabled();
		expect(action).toHaveClass("text-success", "animate-grey-late");
	});

	it("can hold the focus while other work holds it, and ignores a press", async () => {
		const clicks: MouseEvent[] = [];
		render(RowAction, {
			props: {
				held: true,
				"aria-label": "Edit reply",
				onclick: (event) => clicks.push(event),
				children: glyph,
			},
		});
		const action = screen.getByRole("button");

		action.focus();
		await fireEvent.click(action);

		expect(action).toHaveFocus();
		expect(clicks).toEqual([]);
	});

	it("can hold the focus while busy, and ignores a press", async () => {
		const clicks: MouseEvent[] = [];
		render(RowAction, {
			props: {
				busy: true,
				"aria-label": "Stage file",
				onclick: (event) => clicks.push(event),
				children: glyph,
			},
		});
		const action = screen.getByRole("button");

		action.focus();
		await fireEvent.click(action);

		expect(action).toHaveFocus();
		expect(action).toHaveAttribute("aria-disabled", "true");
		expect(clicks).toEqual([]);
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(RowAction, {
			props: {
				"aria-label": "Hide topic",
				onclick: (event) => clicks.push(event),
				children: glyph,
			},
		});

		await fireEvent.click(screen.getByRole("button"));

		expect(clicks).toHaveLength(1);
	});
});
