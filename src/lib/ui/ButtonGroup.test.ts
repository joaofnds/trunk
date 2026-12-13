import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import JoinedButtons from "../../__tests__/helpers/joined-buttons.svelte";

describe("ButtonGroup", () => {
	it("groups both actions inside one neutral frame", () => {
		render(JoinedButtons);

		const group = screen.getByRole("group");
		expect(group).toHaveClass("ring-border", "divide-border");
		expect(group).toContainElement(
			screen.getByRole("button", { name: "Pull" }),
		);
		expect(group).toContainElement(
			screen.getByRole("button", { name: "Options" }),
		);
	});

	it("stands at the control height its joined buttons gave up", () => {
		render(JoinedButtons);

		expect(screen.getByRole("group")).toHaveClass("h-control", "items-stretch");
	});

	it.each([
		["xs", "h-control-xs"],
		["sm", "h-control-sm"],
		["base", "h-control-base"],
		["md", "h-control"],
		["lg", "h-control-lg"],
	] as const)(
		"stands at the %s control height when that size is named",
		(size, height) => {
			render(JoinedButtons, { props: { size } });

			expect(screen.getByRole("group")).toHaveClass(height);
		},
	);
});
