import { fireEvent, render, screen } from "@testing-library/svelte";

import { describe, expect, it } from "vitest";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import {
	heldButton,
	label,
	REASON,
} from "../../__tests__/helpers/ui/held-button.js";
import Button from "./Button.svelte";

describe(Button, () => {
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

	it.each([
		["primary", "hover:bg-accent-strong", "active:bg-accent-pressed"],
		["secondary", "hover:bg-hover", "active:bg-selected-segment"],
		["ghost", "hover:bg-hover", "active:bg-selected-segment"],
		["accent", "hover:bg-accent-bg-hover", "active:bg-accent-bg-pressed"],
		["danger", "hover:bg-danger-bg-hover", "active:bg-danger-bg-pressed"],
		["success", "hover:bg-success-bg-hover", "active:bg-success-bg-pressed"],
		["warning", "hover:bg-warning-bg-hover", "active:bg-warning-bg-pressed"],
		[
			"incoming",
			"hover:bg-merge-incoming-bg-hover",
			"active:bg-merge-incoming-bg-pressed",
		],
	] as const)(
		"steps the %s variant's fill under the pointer and again while it is pressed",
		(variant, hovered, pressed) => {
			render(Button, { props: { variant, children: label } });

			expect(screen.getByRole("button")).toHaveClass(hovered, pressed);
		},
	);

	it("fades its colors over the fast duration, and not under reduced motion", () => {
		render(Button, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"transition-colors",
			"motion-reduce:transition-none",
		);
	});

	it("anchors a badge a caller places inside it", () => {
		render(Button, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass("relative");
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(Button, {
			props: { onclick: (event) => clicks.push(event), children: label },
		});

		await fireEvent.click(screen.getByRole("button"));

		expect(clicks).toHaveLength(1);
	});

	describe("when disabled", () => {
		it("says so", () => {
			render(Button, { props: { disabled: true, children: label } });

			expect(screen.getByRole("button")).toBeDisabled();
		});

		it("can hold the focus, so its own press does not lose it", () => {
			render(Button, { props: { disabled: true, children: label } });
			const button = screen.getByRole("button");

			button.focus();

			expect(button).toHaveFocus();
		});

		it("still says what it is under the pointer", () => {
			render(Button, {
				props: { disabled: true, tooltip: "Undo", children: label },
			});

			expect(tooltipOver(screen.getByRole("button"))).toBe("Undo");
		});

		it("ignores a press", async () => {
			const clicks: MouseEvent[] = [];
			render(Button, {
				props: {
					disabled: true,
					onclick: (event) => clicks.push(event),
					children: label,
				},
			});

			await fireEvent.click(screen.getByRole("button"));

			expect(clicks).toEqual([]);
		});

		it("submits nothing", async () => {
			render(Button, {
				props: { disabled: true, type: "submit", children: label },
			});

			const goesOn = await fireEvent.click(screen.getByRole("button"));

			expect(goesOn).toBe(false);
		});

		it.each([
			"primary",
			"secondary",
			"accent",
			"danger",
			"success",
			"warning",
			"incoming",
		] as const)("greys the %s variant, with no fade", (variant) => {
			render(Button, { props: { variant, disabled: true, children: label } });

			const button = screen.getByRole("button");
			expect(button).toHaveClass(
				"bg-muted-bg",
				"border-border",
				"text-text-disabled",
			);
			expect(button.className).not.toMatch(/opacity/);
		});

		it("greys only the label of a ghost, which keeps no fill or frame", () => {
			render(Button, {
				props: { variant: "ghost", disabled: true, children: label },
			});

			const button = screen.getByRole("button");
			expect(button).toHaveClass("text-text-disabled");
			expect(button).not.toHaveClass("bg-muted-bg");
		});

		it("keeps a primary button's weight, so its width holds still", () => {
			render(Button, {
				props: { variant: "primary", disabled: true, children: label },
			});

			expect(screen.getByRole("button")).toHaveClass("font-medium");
		});

		it("does not raise a toggle that is on", () => {
			render(Button, {
				props: { "aria-pressed": "true", disabled: true, children: label },
			});

			expect(screen.getByRole("button").className).not.toMatch(/aria-pressed:/);
		});
	});

	describe("when pressed", () => {
		it("raises a toggle that is on in the selected segment's fill and a strong frame", () => {
			render(Button, { props: { "aria-pressed": "true", children: label } });

			const button = screen.getByRole("button");
			expect(button).toHaveClass(
				"aria-pressed:bg-selected-segment",
				"aria-pressed:text-text-strong",
				"aria-pressed:border-border-strong",
			);
			expect(button.className).not.toMatch(/aria-pressed:\S*accent/);
		});

		it("keeps a joined toggle's seam as its group draws it", () => {
			render(Button, {
				props: { joined: true, "aria-pressed": "true", children: label },
			});

			const button = screen.getByRole("button");
			expect(button).toHaveClass("aria-pressed:bg-selected-segment");
			expect(button.className).not.toMatch(/aria-pressed:border-/);
		});
	});

	describe("with a reason it cannot be pressed", () => {
		it("is disabled, and gives the reason in place of its tooltip", () => {
			heldButton({ tooltip: "Copy the threads" });

			const button = screen.getByRole("button", { name: "Save" });
			expect(button).toBeDisabled();
			expect(button).toHaveAttribute("data-tooltip", REASON);
			expect(button).toHaveAccessibleDescription(REASON);
		});

		it("ignores a press", async () => {
			const clicks: MouseEvent[] = [];
			heldButton({ onclick: (event: MouseEvent) => clicks.push(event) });

			await fireEvent.click(screen.getByRole("button"));

			expect(clicks).toEqual([]);
		});

		it("draws as a disabled one does", () => {
			heldButton({ variant: "primary" });

			expect(screen.getByRole("button")).toHaveClass(
				"bg-muted-bg",
				"text-text-disabled",
			);
		});
	});

	describe("when busy", () => {
		it("says it is busy and cannot be pressed, and keeps the focus", async () => {
			const { rerender } = render(Button, { props: { children: label } });
			const button = screen.getByRole("button");
			button.focus();

			await rerender({ busy: true });

			expect(button).toHaveAttribute("aria-busy", "true");
			expect(button).toHaveAttribute("aria-disabled", "true");
			expect(button).toHaveFocus();
		});

		it("holds its fill still under the pointer", () => {
			render(Button, { props: { busy: true, children: label } });

			expect(screen.getByRole("button").className).not.toMatch(
				/(hover|active):bg-/,
			);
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
