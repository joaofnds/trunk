import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Chip from "./Chip.svelte";

const label = createRawSnippet(() => ({
	render: () => "<span>a1b2c3d</span>",
}));

const refName = createRawSnippet(() => ({
	render: () => "<span>main</span>",
}));

describe(Chip, () => {
	it("is a button that submits nothing", () => {
		render(Chip, { props: { children: label } });

		expect(screen.getByRole("button", { name: "a1b2c3d" })).toHaveAttribute(
			"type",
			"button",
		);
	});

	it("deepens its accent tint under the pointer unless a tone is named", () => {
		render(Chip, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"hover:bg-chip-accent-bg-hover",
		);
	});

	it("fades its colors over the fast duration, and not under reduced motion", () => {
		render(Chip, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"transition-colors",
			"motion-reduce:transition-none",
		);
	});

	it("deepens its muted tint under the pointer under the neutral tone", () => {
		render(Chip, { props: { tone: "neutral", children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"text-text",
			"hover:bg-muted-bg-hover",
		);
	});

	it("deepens its warning tint under the pointer under the warning tone", () => {
		render(Chip, { props: { tone: "warning", children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"text-warning",
			"hover:bg-warning-bg-hover",
		);
	});

	it("deepens its lane tint under the pointer under the lane tone", () => {
		render(Chip, { props: { tone: "lane", children: refName } });

		expect(screen.getByRole("button")).toHaveClass("chip-lane-hover");
	});

	it("is set in the sans face under the lane tone, as the graph's ref pill is", () => {
		render(Chip, { props: { tone: "lane", children: refName } });

		expect(screen.getByRole("button")).toHaveClass("font-sans");
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(Chip, {
			props: { onclick: (event) => clicks.push(event), children: label },
		});

		await fireEvent.click(screen.getByRole("button"));

		expect(clicks).toHaveLength(1);
	});

	it("reports a right click to its caller", async () => {
		const menus: MouseEvent[] = [];
		render(Chip, {
			props: { oncontextmenu: (event) => menus.push(event), children: label },
		});

		await fireEvent.contextMenu(screen.getByRole("button"));

		expect(menus).toHaveLength(1);
	});

	describe("when told to truncate", () => {
		it("never grows past its whole width", () => {
			render(Chip, { props: { truncate: true, children: label } });

			expect(screen.getByRole("button")).toHaveClass("max-w-max");
		});
	});

	describe("as a label", () => {
		it("names a ref without being a control", () => {
			render(Chip, { props: { variant: "label", children: refName } });

			expect(screen.queryByRole("button")).toBeNull();
			expect(screen.getByText("main")).toBeVisible();
		});

		it("shows none of the cues of a control", () => {
			const { container } = render(Chip, {
				props: { variant: "label", children: refName },
			});

			const chip = container.firstElementChild;
			expect(chip).not.toHaveClass("cursor-pointer");
			expect(chip).not.toHaveClass("hover:bg-chip-accent-bg-hover");
		});
	});
});
