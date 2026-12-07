import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import StatusDot, { type StatusDotTone } from "./StatusDot.svelte";

function dot(tone: StatusDotTone): Element {
	const { container } = render(StatusDot, { props: { tone } });

	return container.firstElementChild as Element;
}

describe("StatusDot", () => {
	it.each(["on", "off", "attention", "fault", "busy"] as const)(
		"is decoration in the %s tone, which the words beside it carry for assistive tech",
		(tone) => {
			expect(dot(tone)).toHaveAttribute("aria-hidden", "true");
		},
	);

	it.each([
		["on", "bg-success"],
		["off", "bg-text-subtle"],
		["attention", "bg-warning"],
		["fault", "bg-danger"],
	] as const)(
		"paints the %s tone as one flat dot, with no ring",
		(tone, paint) => {
			const drawn = dot(tone);

			expect(drawn).toHaveClass(paint, "size-2", "rounded-full");
			expect(drawn.className).not.toMatch(/\bring-/);
		},
	);

	it("turns the app's spinner while a step is under way, still where reduced motion is preferred", () => {
		const busy = dot("busy");

		const glyph = busy.querySelector("svg");

		expect(busy).toHaveClass("text-accent");
		expect(glyph).toHaveClass(
			"lucide-loader-circle",
			"animate-spin",
			"motion-reduce:animate-none",
		);
		expect(glyph).toHaveAttribute("width", "12");
	});
});
