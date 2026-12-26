import { render } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import { takenPill } from "../../__tests__/helpers/ui/taken-pill.js";
import StatusPill from "./StatusPill.svelte";

const label = createRawSnippet(() => ({
	render: () => "<span>Taken</span>",
}));

describe(StatusPill, () => {
	it("is a framed pill of the small control height, set in the sans face", () => {
		render(StatusPill, { props: { children: label } });

		expect(takenPill()).toHaveClass(
			"inline-flex",
			"h-control-sm",
			"rounded-full",
			"border",
			"font-sans",
			"text-small",
		);
	});

	it("outlines an open state in the muted text unless a tone is named", () => {
		render(StatusPill, { props: { children: label } });

		expect(takenPill()).toHaveClass("border-border", "text-text-muted");
	});

	it.each([
		["done", "text-success"],
		["lane", "status-lane"],
	] as const)("paints the %s tone", (tone, paint) => {
		render(StatusPill, { props: { tone, children: label } });

		expect(takenPill()).toHaveClass(paint);
	});
});
