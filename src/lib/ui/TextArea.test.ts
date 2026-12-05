import { fireEvent, render, screen } from "@testing-library/svelte";
import { createAttachmentKey } from "svelte/attachments";
import { describe, expect, it } from "vitest";
import TextArea from "./TextArea.svelte";

describe("TextArea", () => {
	it("is a multi-line text box holding its value", () => {
		render(TextArea, { props: { "aria-label": "Body", value: "Fix it" } });

		const field = screen.getByRole("textbox", { name: "Body" });
		expect(field).toHaveValue("Fix it");
		expect(field.tagName).toBe("TEXTAREA");
	});

	it("frames the field inside its box on the page color", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass(
			"shadow-field",
			"bg-bg",
			"rounded",
		);
	});

	it("sets its lines on the prose leading, so a row stands as tall as a one-line field", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass(
			"text-callout",
			"leading-prose",
			"py-1",
		);
	});

	it("lets the user drag it taller or shorter", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass("resize-y");
	});

	it("rings its focus in the accent over its frame", () => {
		render(TextArea, { props: { "aria-label": "Body" } });

		expect(screen.getByRole("textbox")).toHaveClass(
			"focus-visible:outline-2",
			"focus-visible:-outline-offset-1",
			"focus-visible:outline-accent",
		);
	});

	it("greys its text while disabled rather than fading", () => {
		render(TextArea, { props: { "aria-label": "Body", disabled: true } });

		const field = screen.getByRole("textbox");
		expect(field).toHaveClass("disabled:text-text-disabled");
		expect(field.className).not.toMatch(/opacity/);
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

	describe("filling its box", () => {
		it("takes the height its caller gives it and no resize handle", () => {
			render(TextArea, { props: { "aria-label": "Body", fill: true } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass("h-full", "resize-none");
			expect(field).not.toHaveClass("resize-y");
		});
	});

	describe("bare", () => {
		it("draws no frame, fill or ring of its own", () => {
			render(TextArea, { props: { "aria-label": "Reply", variant: "bare" } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass(
				"bg-transparent",
				"resize-none",
				"focus:outline-hidden",
			);
			expect(field).not.toHaveClass("shadow-field");
			expect(field).not.toHaveClass("text-callout");
		});
	});

	describe("as code", () => {
		it("sets its text in the mono face on the code leading, over its caller's surface", () => {
			render(TextArea, { props: { "aria-label": "Output", variant: "code" } });

			const field = screen.getByRole("textbox");
			expect(field).toHaveClass(
				"font-mono",
				"text-callout",
				"leading-code",
				"bg-transparent",
				"resize-none",
			);
			expect(field).not.toHaveClass("shadow-field");
		});

		it("rings its focus inside its edges, since it runs to them", () => {
			render(TextArea, { props: { "aria-label": "Output", variant: "code" } });

			expect(screen.getByRole("textbox")).toHaveClass(
				"focus-visible:outline-2",
				"focus-visible:-outline-offset-2",
				"focus-visible:outline-accent",
			);
		});
	});
});
