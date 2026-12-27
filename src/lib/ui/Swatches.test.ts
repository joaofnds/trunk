import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import Swatches from "./Swatches.svelte";

const CHOICES = [
	{ value: 0, name: "Blue", color: "var(--lane-0)" },
	{ value: 1, name: "Orange", color: "var(--lane-1)" },
	{ value: 2, name: "Pink", color: "var(--lane-2)" },
];

describe(Swatches, () => {
	let chosen: number[];

	beforeEach(() => {
		chosen = [];
		render(Swatches<number>, {
			props: {
				label: "Color",
				choices: CHOICES,
				value: 1,
				onselect: (value) => chosen.push(value),
			},
		});
	});

	it("names each color of one set and reports the chosen one", () => {
		expect(
			screen.getByRole("radiogroup", { name: "Color" }),
		).toBeInTheDocument();
		expect(screen.getByRole("radio", { checked: true })).toHaveAccessibleName(
			"Orange",
		);
	});

	it("fills a swatch with its color", () => {
		const { style } = screen.getByRole("radio", { name: "Pink" });

		expect(style.getPropertyValue("--lane")).toBe("var(--lane-2)");
	});

	it("reports the color pressed", async () => {
		await fireEvent.click(screen.getByRole("radio", { name: "Pink" }));

		expect(chosen).toEqual([2]);
	});

	it.each([
		{ key: "ArrowRight", from: "Orange", to: "Pink", value: 2 },
		{ key: "ArrowDown", from: "Orange", to: "Pink", value: 2 },
		{ key: "ArrowLeft", from: "Orange", to: "Blue", value: 0 },
		{ key: "ArrowUp", from: "Orange", to: "Blue", value: 0 },
		{ key: "ArrowRight", from: "Pink", to: "Blue", value: 0 },
		{ key: "ArrowLeft", from: "Blue", to: "Pink", value: 2 },
	])("goes from $from to $to on $key", async ({ key, from, to, value }) => {
		const radio = screen.getByRole("radio", { name: from });

		await fireEvent.keyDown(radio, { key });

		expect(screen.getByRole("radio", { name: to })).toHaveFocus();
		expect(chosen).toEqual([value]);
	});

	it.each(["Enter", "Tab"])("leaves %s alone", async (key) => {
		const radio = screen.getByRole("radio", { name: "Orange" });

		const untouched = await fireEvent.keyDown(radio, { key });

		expect(untouched).toBe(true);
		expect(chosen).toEqual([]);
	});
});
