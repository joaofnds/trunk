import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { TRAILING_SPACE } from "../../__tests__/helpers/diff-parts.js";
import { revealFirstStretch } from "../../__tests__/helpers/merge/revealed-text.js";
import MergeText from "./MergeText.svelte";

describe(MergeText, () => {
	const text = " \t".repeat(10_000);

	function showLongToken() {
		const { container } = render(MergeText, {
			text,
			showInvisibles: true,
			trailingStart: text.length,
		});

		return {
			container,
			marks: () => container.querySelectorAll("[data-glyph]").length,
		};
	}

	it("marks the whitespace of a long token only where it is in view", async () => {
		const { container, marks } = showLongToken();

		await revealFirstStretch(container);

		expect(marks()).toBeGreaterThan(0);
		expect(marks()).toBeLessThan(1024);
	});

	it("marks little of it before any is in view", () => {
		const { marks } = showLongToken();

		expect(marks()).toBeLessThan(1024);
	});

	it("keeps the whole text, with none of it trailing before more source code", async () => {
		const { container } = showLongToken();

		await revealFirstStretch(container);

		expect(container.textContent).toBe(text);
		expect(container.querySelector(TRAILING_SPACE)).toBeNull();
	});
});
