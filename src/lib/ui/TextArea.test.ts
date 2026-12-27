import { fireEvent, render, screen } from "@testing-library/svelte";
import { createAttachmentKey } from "svelte/attachments";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import TextArea from "./TextArea.svelte";

describe(TextArea, () => {
	it("is a multi-line text box holding its value", () => {
		render(TextArea, { props: { "aria-label": "Body", value: "Fix it" } });

		const field = screen.getByRole("textbox", { name: "Body" });
		expect(field).toHaveValue("Fix it");
		expect(field.tagName).toBe("TEXTAREA");
	});

	it("sits on the page color in the callout step", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass("bg-bg", "text-callout");
	});

	it("sets what is written in it in the text font, since a field holds a message", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass("font-prose");
	});

	it("lets the user drag it taller or shorter", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass("resize-y");
	});

	it("steps its frame up while it has the focus, and draws no ring", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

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
		render(TextArea, { props: { "aria-label": "Body", readonly: true } });

		expect(screen.getByRole("textbox")).toHaveClass(
			"read-only:focus-visible:outline-2",
			"read-only:focus-visible:-outline-offset-1",
			"read-only:focus-visible:outline-accent",
		);
	});

	it("greys its text while disabled rather than fading", () => {
		render(TextArea, { props: { "aria-label": "Body", disabled: true } });

		const field = screen.getByRole("textbox");
		expect(field).toHaveClass("disabled:text-text-disabled");
		expect(field.className).not.toMatch(/opacity/);
	});

	it("fills its frame with the muted grey when nobody can type in it, disabled or read-only", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass("read-only:bg-muted-bg");
	});

	describe("with a hint", () => {
		const HINT = "Description (optional)";

		it("shows the hint while it is empty", () => {
			render(TextArea, { props: { "aria-label": "Body", placeholder: HINT } });

			expect(screen.getByText(HINT)).toBeInTheDocument();
		});

		it("takes the hint away once there is text in it", async () => {
			render(TextArea, { props: { "aria-label": "Body", placeholder: HINT } });

			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "F" },
			});

			expect(screen.queryByText(HINT)).toBeNull();
		});

		it("never hands the hint to the browser, which lays it out wider than the area under a page zoom", () => {
			render(TextArea, { props: { "aria-label": "Body", placeholder: HINT } });

			expect(screen.getByRole("textbox")).not.toHaveAttribute("placeholder");
		});

		it("tells assistive tech the hint once, on the field", () => {
			render(TextArea, { props: { "aria-label": "Body", placeholder: HINT } });

			expect(screen.getByRole("textbox")).toHaveAttribute(
				"aria-placeholder",
				HINT,
			);
			expect(screen.getByText(HINT)).toHaveAttribute("aria-hidden", "true");
		});

		it("lets a press on the hint through to the text", () => {
			render(TextArea, { props: { "aria-label": "Body", placeholder: HINT } });

			expect(screen.getByText(HINT)).toHaveClass("pointer-events-none");
		});

		it("greys the hint with the text while disabled", () => {
			render(TextArea, {
				props: { "aria-label": "Body", placeholder: HINT, disabled: true },
			});

			expect(screen.getByText(HINT)).toHaveClass(
				"peer-disabled:text-text-disabled",
			);
		});
	});

	it("hands its other attributes and events to the textarea", () => {
		const keys: string[] = [];
		render(TextArea, {
			props: {
				"aria-label": "Body",
				rows: 4,
				onkeydown: (event: KeyboardEvent) => keys.push(event.key),
			},
		});

		const field = screen.getByRole("textbox");
		fireEvent.keyDown(field, { key: "Enter" });

		expect(field).toHaveAttribute("rows", "4");
		expect(keys).toEqual(["Enter"]);
	});

	it.each([
		["composing", { isComposing: true }],
		["ending a composition, as WebKit reports it", { keyCode: 229 }],
	])("keeps a key from its caller for an input method %s", (_, state) => {
		const keys: string[] = [];
		render(TextArea, {
			props: {
				"aria-label": "Body",
				onkeydown: (event: KeyboardEvent) => keys.push(event.key),
			},
		});

		fireEvent.keyDown(screen.getByRole("textbox"), { key: "Enter", ...state });

		expect(keys).toEqual([]);
	});

	it("hands the textarea to an attachment", () => {
		const attached: HTMLElement[] = [];
		render(TextArea, {
			props: {
				"aria-label": "Body",
				[createAttachmentKey()]: (node: HTMLElement) => {
					attached.push(node);
				},
			},
		});

		expect(attached).toEqual([screen.getByRole("textbox")]);
	});

	it("binds its textarea to a ref", () => {
		let ref: HTMLTextAreaElement | null | undefined;

		render(TextArea, {
			props: {
				"aria-label": "Body",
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

	it("clears its ref once the textarea is gone", () => {
		let ref: HTMLTextAreaElement | null | undefined;
		const { unmount } = render(TextArea, {
			props: {
				"aria-label": "Body",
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

	describe("filling its box", () => {
		it("draws no resize handle, since its caller gives it its height", () => {
			render(TextArea, { props: { "aria-label": "Body", fill: true } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass("resize-none");
			expect(field).not.toHaveClass("resize-y");
		});
	});

	describe("bare", () => {
		it("draws no fill, handle or ring of its own", () => {
			render(TextArea, { props: { "aria-label": "Reply", variant: "bare" } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass(
				"bg-transparent",
				"resize-none",
				"focus:outline-hidden",
			);
			expect(field).not.toHaveClass("read-only:bg-muted-bg");
			expect(field).not.toHaveClass("text-callout");
		});
	});

	describe("as code", () => {
		beforeEach(() => {
			document.documentElement.style.setProperty(
				"--color-text",
				"rgb(1, 2, 3)",
			);
		});

		afterEach(() => {
			document.documentElement.style.removeProperty("--color-text");
		});

		it("runs over its caller's surface with no fill or handle", () => {
			render(TextArea, { props: { "aria-label": "Output", variant: "code" } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass("bg-transparent", "resize-none");
			expect(field).not.toHaveClass("read-only:bg-muted-bg");
		});

		it("takes its face, size and leading from the pane it fills", () => {
			render(TextArea, { props: { "aria-label": "Output", variant: "code" } });

			expect(screen.getByRole("textbox").className).not.toMatch(
				/\b(font-|leading-|text-(callout|body|small|title)\b)/,
			);
		});

		it("is one layer of the pane its caller stacks, with no box around it", () => {
			const { container } = render(TextArea, {
				props: { "aria-label": "Output", variant: "code" },
			});

			expect(container.firstElementChild).toBe(screen.getByRole("textbox"));
		});

		it("hides its own text and keeps its caret over text its caller paints", () => {
			render(TextArea, {
				props: { "aria-label": "Output", variant: "code", painted: true },
			});

			const field = getComputedStyle(screen.getByRole("textbox"));
			expect(field.color).toBe("rgba(0, 0, 0, 0)");
			expect(field.caretColor).toBe("rgb(1, 2, 3)");
		});

		it("shows its own text unless its caller paints it", () => {
			render(TextArea, { props: { "aria-label": "Output", variant: "code" } });

			expect(getComputedStyle(screen.getByRole("textbox")).color).not.toBe(
				"rgba(0, 0, 0, 0)",
			);
		});

		it("leaves its focus to its caret while it can be typed into", () => {
			render(TextArea, { props: { "aria-label": "Output", variant: "code" } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass("not-read-only:focus:outline-hidden");
			expect(field.className).not.toMatch(
				/(^|\s)focus(-visible)?:outline-accent/,
			);
		});

		it("rings its focus inside its edges while read-only, since it has no caret", () => {
			render(TextArea, {
				props: { "aria-label": "Output", variant: "code", readonly: true },
			});

			expect(screen.getByRole("textbox")).toHaveClass(
				"read-only:focus-visible:outline-2",
				"read-only:focus-visible:-outline-offset-2",
				"read-only:focus-visible:outline-accent",
			);
		});
	});
});
