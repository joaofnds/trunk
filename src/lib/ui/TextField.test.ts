import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { createAttachmentKey } from "svelte/attachments";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import TextField from "./TextField.svelte";

const glyph = createRawSnippet(() => ({
	render: () => '<svg data-testid="glyph"></svg>',
}));
const counter = createRawSnippet(() => ({
	render: () => '<span data-testid="counter">3/72</span>',
}));

describe("TextField", () => {
	beforeEach(() => {
		document.documentElement.style.setProperty("--field-mark-gutter", "44px");
	});

	afterEach(() => {
		document.documentElement.style.removeProperty("--field-mark-gutter");
	});

	it("is a text box holding its value", () => {
		render(TextField, { props: { "aria-label": "Branch", value: "main" } });

		expect(screen.getByRole("textbox", { name: "Branch" })).toHaveValue("main");
	});

	it("takes text unless told another type", () => {
		render(TextField, { props: { "aria-label": "Branch" } });

		expect(screen.getByRole("textbox")).toHaveAttribute("type", "text");
	});

	it("frames the field inside its box on the page color", () => {
		render(TextField, { props: { "aria-label": "Branch" } });

		expect(screen.getByRole("textbox")).toHaveClass(
			"shadow-field",
			"bg-bg",
			"rounded",
			"text-callout",
		);
	});

	it("sets prose in the text font", () => {
		render(TextField, { props: { "aria-label": "Summary", prose: true } });

		expect(screen.getByRole("textbox")).toHaveClass("font-prose");
	});

	it("keeps a name in the interface font", () => {
		render(TextField, { props: { "aria-label": "Branch" } });

		expect(screen.getByRole("textbox")).not.toHaveClass("font-prose");
	});

	it.each([
		["sm", "h-control-sm"],
		["md", "h-control"],
		["lg", "h-control-lg"],
	] as const)("stands %s at its control height", (size, height) => {
		render(TextField, { props: { "aria-label": "Branch", size } });

		expect(screen.getByRole("textbox")).toHaveClass(height);
	});

	it("stands at the medium control height unless a size is named", () => {
		render(TextField, { props: { "aria-label": "Branch" } });

		expect(screen.getByRole("textbox")).toHaveClass("h-control");
	});

	it("steps its frame up while it has the focus, and draws no ring", () => {
		render(TextField, { props: { "aria-label": "Branch" } });

		const field = screen.getByRole("textbox");
		expect(field).toHaveClass(
			"focus:shadow-field-focus",
			"not-read-only:focus:outline-hidden",
		);
		expect(field.className).not.toMatch(
			/(^|\s)focus(-visible)?:outline-accent/,
		);
	});

	it("rings its focus in the accent while read-only, since it has no caret", () => {
		render(TextField, { props: { "aria-label": "Branch", readonly: true } });

		expect(screen.getByRole("textbox")).toHaveClass(
			"read-only:focus-visible:outline-2",
			"read-only:focus-visible:-outline-offset-1",
			"read-only:focus-visible:outline-accent",
		);
	});

	it("greys its text while disabled rather than fading", () => {
		render(TextField, { props: { "aria-label": "Branch", disabled: true } });

		const field = screen.getByRole("textbox");
		expect(field).toBeDisabled();
		expect(field).toHaveClass(
			"disabled:text-text-disabled",
			"disabled:placeholder:text-text-disabled",
		);
		expect(field.className).not.toMatch(/opacity/);
	});

	it.each([
		["field", {}],
		["title", { variant: "title" }],
		["field with a glyph", { leading: glyph }],
	] as const)(
		"fills its frame with the muted grey as a %s nobody can type in, disabled or read-only",
		(_, shape) => {
			render(TextField, { props: { "aria-label": "Branch", ...shape } });

			expect(screen.getByRole("textbox")).toHaveClass("read-only:bg-muted-bg");
		},
	);

	it("hands its other attributes and events to the input", () => {
		const keys: string[] = [];
		render(TextField, {
			props: {
				id: "branch-name",
				"aria-label": "Branch",
				placeholder: "feature/name",
				onkeydown: (event: KeyboardEvent) => keys.push(event.key),
			},
		});

		const field = screen.getByRole("textbox");
		fireEvent.keyDown(field, { key: "Enter" });

		expect(field).toHaveAttribute("id", "branch-name");
		expect(field).toHaveAttribute("placeholder", "feature/name");
		expect(keys).toEqual(["Enter"]);
	});

	it.each([
		["composing", { isComposing: true }],
		["ending a composition, as WebKit reports it", { keyCode: 229 }],
	])("keeps a key from its caller for an input method %s", (_, state) => {
		const keys: string[] = [];
		render(TextField, {
			props: {
				"aria-label": "Branch",
				onkeydown: (event: KeyboardEvent) => keys.push(event.key),
			},
		});

		fireEvent.keyDown(screen.getByRole("textbox"), { key: "Enter", ...state });

		expect(keys).toEqual([]);
	});

	it("hands the input to an attachment", () => {
		const attached: HTMLElement[] = [];
		render(TextField, {
			props: {
				"aria-label": "Branch",
				[createAttachmentKey()]: (node: HTMLElement) => {
					attached.push(node);
				},
			},
		});

		expect(attached).toEqual([screen.getByRole("textbox")]);
	});

	it("binds its input to a ref", () => {
		let ref: HTMLInputElement | null | undefined;

		render(TextField, {
			props: {
				"aria-label": "Branch",
				get ref() {
					return ref;
				},
				set ref(element) {
					ref = element;
				},
			},
		});

		expect(ref).toBe(screen.getByRole("textbox"));
	});

	it("clears its ref once the input is gone", () => {
		let ref: HTMLInputElement | null | undefined;
		const { unmount } = render(TextField, {
			props: {
				"aria-label": "Branch",
				get ref() {
					return ref;
				},
				set ref(element) {
					ref = element;
				},
			},
		});

		unmount();

		expect(ref).toBeNull();
	});

	describe("as a title", () => {
		it("sets its text in the title step, strong, inside the field frame", () => {
			render(TextField, { props: { "aria-label": "Title", variant: "title" } });

			expect(screen.getByRole("textbox")).toHaveClass(
				"text-title",
				"font-semibold",
				"text-text-strong",
				"shadow-field",
				"focus:shadow-field-focus",
			);
		});
	});

	describe("in a palette", () => {
		it("runs edge to edge on the raised surface, ruled under", () => {
			render(TextField, {
				props: { "aria-label": "Search", variant: "palette" },
			});

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass(
				"bg-surface-raised",
				"border-b",
				"border-border",
				"text-body",
				"focus:outline-hidden",
			);
			expect(field).not.toHaveClass("shadow-field");
		});
	});

	describe("bare", () => {
		it("draws no frame, fill or ring of its own", () => {
			render(TextField, { props: { "aria-label": "Find", variant: "bare" } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass("bg-transparent", "focus:outline-hidden");
			expect(field).not.toHaveClass("shadow-field");
			expect(field).not.toHaveClass("read-only:bg-muted-bg");
			expect(field).not.toHaveClass("text-callout");
		});
	});

	describe("with a leading glyph", () => {
		it("lays the glyph over the start of the field, clear of the text", () => {
			render(TextField, { props: { "aria-label": "Filter", leading: glyph } });

			const field = screen.getByRole("textbox");
			const over = screen.getByTestId("glyph").parentElement;
			expect(field).toHaveClass("shadow-field", "bg-bg", "h-control", "pl-6");
			expect(over).toHaveClass("justify-self-start", "pointer-events-none");
			expect(over).toHaveAttribute("aria-hidden", "true");
		});

		it("steps the field's own frame up while it has the focus", () => {
			render(TextField, { props: { "aria-label": "Filter", leading: glyph } });

			expect(screen.getByRole("textbox")).toHaveClass(
				"focus:shadow-field-focus",
				"not-read-only:focus:outline-hidden",
			);
		});
	});

	describe("with a trailing mark", () => {
		it("lays the mark over the end of the field, clear of the text", () => {
			render(TextField, {
				props: { "aria-label": "Summary", trailing: counter },
			});

			const field = screen.getByRole("textbox");
			const over = screen.getByTestId("counter").parentElement;
			expect(getComputedStyle(field).paddingRight).toBe("44px");
			expect(over).toHaveClass("justify-self-end", "pointer-events-none");
		});
	});

	describe("with a glyph and a mark", () => {
		it("starts the text past the glyph and stops it short of the mark", () => {
			render(TextField, {
				props: { "aria-label": "Summary", leading: glyph, trailing: counter },
			});

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass("pl-6");
			expect(getComputedStyle(field).paddingRight).toBe("44px");
		});
	});
});
