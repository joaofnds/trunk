import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import Button from "./Button.svelte";

const label = createRawSnippet(() => ({ render: () => "<span>Save</span>" }));

describe("Button", () => {
	it("is a button that submits nothing unless told to", () => {
		render(Button, { props: { children: label } });

		expect(screen.getByRole("button", { name: "Save" })).toHaveAttribute(
			"type",
			"button",
		);
	});

	it("submits the form it sits in when told to", () => {
		render(Button, { props: { type: "submit", children: label } });

		expect(screen.getByRole("button")).toHaveAttribute("type", "submit");
	});

	it("draws the secondary outline unless a variant is named", () => {
		render(Button, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass("border-border");
	});

	it.each([
		["primary", "bg-accent"],
		["ghost", "hover:bg-hover"],
		["accent", "bg-accent-bg"],
		["danger", "bg-danger-bg"],
		["success", "bg-success-bg"],
		["warning", "bg-warning-bg"],
		["incoming", "bg-merge-incoming-bg"],
	] as const)("paints the %s variant from its token", (variant, paint) => {
		render(Button, { props: { variant, children: label } });

		expect(screen.getByRole("button")).toHaveClass(paint);
	});

	it.each([
		["sm", "h-control-sm"],
		["base", "h-control-base"],
		["md", "h-control"],
		["lg", "h-control-lg"],
	] as const)("stands %s at its control height", (size, height) => {
		render(Button, { props: { size, children: label } });

		expect(screen.getByRole("button")).toHaveClass(height);
	});

	it("stands at the medium control height unless a size is named", () => {
		render(Button, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass("h-control");
	});

	it("fades its colors over the fast duration, and not under reduced motion", () => {
		render(Button, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"transition-colors",
			"motion-reduce:transition-none",
		);
	});

	it("squares an icon button to its height and drops the side padding", () => {
		render(Button, {
			props: { icon: true, "aria-label": "Undo", children: label },
		});

		const button = screen.getByRole("button", { name: "Undo" });
		expect(button).toHaveClass("w-control");
		expect(button).not.toHaveClass("px-3");
	});

	it("squares an xs icon button to the smallest control height", () => {
		render(Button, {
			props: { icon: true, size: "xs", "aria-label": "Close", children: label },
		});

		expect(screen.getByRole("button", { name: "Close" })).toHaveClass(
			"h-control-xs",
			"w-control-xs",
		);
	});

	it("sets an xs text button in the small step, whose line fills the frame", () => {
		render(Button, { props: { size: "xs", children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"h-control-xs",
			"px-2",
			"text-small",
		);
	});

	it("anchors a badge a caller places inside it", () => {
		render(Button, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass("relative");
	});

	describe("when joined into a group", () => {
		it("leaves the frame and the height to the group", () => {
			render(Button, { props: { joined: true, children: label } });

			const button = screen.getByRole("button");
			expect(button).toHaveClass("rounded-none");
			expect(button).not.toHaveClass("rounded");
			expect(button).not.toHaveClass("border");
			expect(button).not.toHaveClass("h-control");
		});

		it("rounds only the corners at the group's ends", () => {
			render(Button, { props: { joined: true, children: label } });

			expect(screen.getByRole("button")).toHaveClass(
				"first:rounded-l",
				"last:rounded-r",
			);
		});
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(Button, {
			props: { onclick: (event) => clicks.push(event), children: label },
		});

		await fireEvent.click(screen.getByRole("button"));

		expect(clicks).toHaveLength(1);
	});

	it("passes its disabled state to the element", () => {
		render(Button, { props: { disabled: true, children: label } });

		expect(screen.getByRole("button")).toBeDisabled();
	});

	it.each([
		"primary",
		"secondary",
		"accent",
		"danger",
		"success",
		"warning",
		"incoming",
	] as const)(
		"greys the %s variant while disabled, with no fade",
		(variant) => {
			render(Button, { props: { variant, disabled: true, children: label } });

			const button = screen.getByRole("button");
			expect(button).toHaveClass(
				"disabled:bg-muted-bg",
				"disabled:border-border",
				"disabled:text-text-disabled",
			);
			expect(button.className).not.toMatch(/opacity/);
		},
	);

	it("greys only the label of a disabled ghost, which keeps no fill or frame", () => {
		render(Button, {
			props: { variant: "ghost", disabled: true, children: label },
		});

		const button = screen.getByRole("button");
		expect(button).toHaveClass("disabled:text-text-disabled");
		expect(button).not.toHaveClass("disabled:bg-muted-bg");
	});

	describe("when pressed", () => {
		it("raises a toggle that is on in the selected segment's fill and a strong frame", () => {
			render(Button, { props: { "aria-pressed": "true", children: label } });

			const button = screen.getByRole("button");
			expect(button).toHaveClass(
				"enabled:aria-pressed:bg-selected-segment",
				"enabled:aria-pressed:text-text-strong",
				"enabled:aria-pressed:border-border-strong",
			);
			expect(button.className).not.toMatch(/aria-pressed:\S*accent/);
		});

		it("keeps a joined toggle's seam as its group draws it", () => {
			render(Button, {
				props: { joined: true, "aria-pressed": "true", children: label },
			});

			const button = screen.getByRole("button");
			expect(button).toHaveClass("enabled:aria-pressed:bg-selected-segment");
			expect(button.className).not.toMatch(/aria-pressed:border-/);
		});
	});

	describe("with a reason it cannot be pressed", () => {
		const REASON = "No threads shown to copy";
		const held = (props = {}) =>
			render(Button, {
				props: { disabledReason: REASON, children: label, ...props },
			});

		it("keeps the focus and the pointer, which open the reason", () => {
			held({ tooltip: "Copy the threads" });

			const button = screen.getByRole("button", { name: "Save" });
			expect(button).toBeEnabled();
			expect(button).toHaveAttribute("aria-disabled", "true");
			expect(button).toHaveAttribute("data-tooltip", REASON);
			expect(button).toHaveAccessibleDescription(REASON);
		});

		it("ignores a press", async () => {
			const clicks: MouseEvent[] = [];
			held({ onclick: (event: MouseEvent) => clicks.push(event) });

			await fireEvent.click(screen.getByRole("button"));

			expect(clicks).toEqual([]);
		});

		it("draws as a disabled one does", () => {
			held({ variant: "primary" });

			expect(screen.getByRole("button")).toHaveClass(
				"bg-muted-bg",
				"text-text-disabled",
			);
		});

		it("gives the reason before the disabled state it also has", () => {
			held({ disabled: true });

			expect(screen.getByRole("button")).toBeEnabled();
		});
	});

	describe("when busy", () => {
		it("says it is busy and unavailable while its element stays enabled", () => {
			render(Button, { props: { busy: true, children: label } });

			const button = screen.getByRole("button");
			expect(button).toHaveAttribute("aria-busy", "true");
			expect(button).toHaveAttribute("aria-disabled", "true");
			expect(button).toBeEnabled();
		});

		it("ignores a press", async () => {
			const clicks: MouseEvent[] = [];
			render(Button, {
				props: {
					busy: true,
					onclick: (event) => clicks.push(event),
					children: label,
				},
			});

			await fireEvent.click(screen.getByRole("button"));

			expect(clicks).toEqual([]);
		});

		it("turns the app's spinner in place of an icon button's glyph", () => {
			render(Button, {
				props: {
					busy: true,
					icon: true,
					"aria-label": "Push",
					children: label,
				},
			});

			const button = screen.getByRole("button", { name: "Push" });
			expect(button.querySelector(".lucide-loader-circle")).toHaveClass(
				"animate-spin",
			);
			expect(button).not.toHaveTextContent("Save");
		});

		it("leads a text button's label with the spinner", () => {
			render(Button, { props: { busy: true, children: label } });

			const button = screen.getByRole("button", { name: "Save" });
			expect(button.firstElementChild).toHaveClass("lucide-loader-circle");
		});

		it("keeps its variant's paint, with the progress cursor", () => {
			render(Button, {
				props: { busy: true, variant: "primary", children: label },
			});

			expect(screen.getByRole("button")).toHaveClass(
				"bg-accent",
				"cursor-progress",
			);
		});
	});

	it("shows its tooltip after the hover delay", async () => {
		render(Button, { props: { tooltip: "Undo", children: label } });

		expect(tooltipOver(screen.getByRole("button"))).toBe("Undo");
	});
});
