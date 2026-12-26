import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Tab from "./Tab.svelte";

const label = createRawSnippet(() => ({ render: () => "<span>Amend</span>" }));
const close = createRawSnippet(() => ({
	render: () => '<button type="button" aria-label="Close"></button>',
}));
const STRIP = { selected: false, children: label };
const FRAMED = {
	...STRIP,
	variant: "framed",
	trailing: close,
} as const;

describe("Tab", () => {
	it("is a tab that submits nothing", () => {
		render(Tab, { props: STRIP });

		expect(screen.getByRole("tab", { name: "Amend" })).toHaveAttribute(
			"type",
			"button",
		);
	});

	it.each([true, false])(
		"tells assistive tech whether it is selected: %s",
		(selected) => {
			render(Tab, { props: { ...STRIP, selected } });

			expect(screen.getByRole("tab")).toHaveAttribute(
				"aria-selected",
				String(selected),
			);
		},
	);

	it("shows the pointer over its share of the strip", () => {
		render(Tab, { props: STRIP });

		expect(screen.getByRole("tab")).toHaveClass("cursor-pointer");
	});

	it("raises the selected tab on the strip's track and strengthens its label", () => {
		render(Tab, { props: STRIP });

		expect(screen.getByRole("tab")).toHaveClass(
			"text-text-subtle",
			"aria-selected:bg-selected-segment",
			"aria-selected:shadow-segment",
			"aria-selected:font-medium",
			"aria-selected:text-text-strong",
		);
	});

	it("brightens a resting tab's label under the pointer, unless it is selected or frozen", () => {
		render(Tab, { props: STRIP });

		expect(screen.getByRole("tab")).toHaveClass(
			"enabled:not-aria-selected:hover:text-text",
		);
	});

	it("leaves a strip tab's place in the Tab order to its caller", () => {
		render(Tab, { props: STRIP });

		expect(screen.getByRole("tab")).not.toHaveAttribute("tabindex");
	});

	describe("framed", () => {
		it("shows the pointer over its whole frame", () => {
			render(Tab, { props: FRAMED });

			expect(screen.getByRole("tab")).toHaveClass("cursor-pointer");
		});

		it.each([
			"text-callout",
			"text-text-subtle",
			"aria-selected:text-text-strong",
		])("leaves the strip's %s to the caller's frame", (stripClass) => {
			render(Tab, { props: FRAMED });

			expect(screen.getByRole("tab")).not.toHaveClass(stripClass);
		});

		it("draws its trailing control beside the tab, never inside it", () => {
			render(Tab, { props: FRAMED });

			expect(screen.getByRole("tab")).not.toContainElement(
				screen.getByLabelText("Close"),
			);
		});

		it("lets presses through to the tab when the trailing slot holds only a status mark", () => {
			const mark = createRawSnippet(() => ({
				render: () => '<span role="status"></span>',
			}));
			render(Tab, {
				props: { ...FRAMED, trailing: mark },
			});

			expect(screen.getByRole("status").parentElement).toHaveStyle({
				pointerEvents: "none",
			});
		});

		it("joins the Tab order", () => {
			render(Tab, { props: FRAMED });

			expect(screen.getByRole("tab")).toHaveAttribute("tabindex", "0");
		});

		it("takes the place in the Tab order its caller gives it", () => {
			render(Tab, { props: { ...FRAMED, tabindex: -1 } });

			expect(screen.getByRole("tab")).toHaveAttribute("tabindex", "-1");
		});
	});

	it("drops the pointer cursor while disabled", () => {
		render(Tab, { props: { ...STRIP, disabled: true } });

		const tab = screen.getByRole("tab");
		expect(tab).toBeDisabled();
		expect(tab).toHaveClass("disabled:cursor-default");
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(Tab, {
			props: { ...STRIP, onclick: (event) => clicks.push(event) },
		});

		await fireEvent.click(screen.getByRole("tab"));

		expect(clicks).toHaveLength(1);
	});
});
