import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import StatusDot from "./StatusDot.svelte";

function dot(tone: "on" | "off" | "attention" | "busy"): Element {
	const { container } = render(StatusDot, { props: { tone } });

	return container.firstElementChild as Element;
}

describe("StatusDot", () => {
	it.each(["on", "off", "attention", "busy"] as const)(
		"is decoration in the %s tone, which the words beside it carry for assistive tech",
		(tone) => {
			expect(dot(tone)).toHaveAttribute("aria-hidden", "true");
		},
	);

	it.each([
		["on", "bg-success"],
		["off", "bg-text-subtle"],
		["attention", "bg-warning"],
	] as const)(
		"paints the %s tone as one flat dot, with no ring",
		(tone, paint) => {
			expect(dot(tone)).toHaveClass(paint, "size-2", "rounded-full");
			expect(dot(tone).className).not.toMatch(/\bring-/);
		},
	);

	it("turns the app's spinner while a step is under way, still where reduced motion is preferred", () => {
		const busy = dot("busy");

		expect(busy).toHaveClass("text-accent");
		expect(busy.querySelector("svg")).toHaveClass(
			"animate-spin",
			"motion-reduce:animate-none",
		);
	});
});
