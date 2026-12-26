import { describe, expect, it } from "vitest";
import { showDot } from "../../__tests__/helpers/ui/shown-status-dot.js";
import StatusDot from "./StatusDot.svelte";

describe(StatusDot, () => {
	it.each(["on", "off", "attention", "fault", "busy"] as const)(
		"is decoration in the %s tone, which the words beside it carry for assistive tech",
		(tone) => {
			expect(showDot(tone)).toHaveAttribute("aria-hidden", "true");
		},
	);

	it("turns the app's spinner while a step is under way, still where reduced motion is preferred", () => {
		const busy = showDot("busy");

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
