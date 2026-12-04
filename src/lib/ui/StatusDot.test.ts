import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import StatusDot from "./StatusDot.svelte";

function dot(tone: "on" | "off" | "attention" | "busy"): Element {
	const { container } = render(StatusDot, { props: { tone } });

	return container.querySelector("span") as Element;
}

describe("StatusDot", () => {
	it("is decoration, which the words beside it carry for assistive tech", () => {
		expect(dot("on")).toHaveAttribute("aria-hidden", "true");
	});

	it.each([
		["on", "bg-success"],
		["off", "bg-text-subtle"],
		["attention", "bg-warning"],
		["busy", "bg-accent"],
	] as const)("paints the %s tone", (tone, paint) => {
		expect(dot(tone)).toHaveClass(paint);
	});

	it("pulses while a step is under way, unless reduced motion is preferred", () => {
		expect(dot("busy")).toHaveClass(
			"animate-pulse",
			"motion-reduce:animate-none",
		);
	});
});
