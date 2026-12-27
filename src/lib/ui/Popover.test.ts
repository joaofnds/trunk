import { screen } from "@testing-library/svelte";

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	showBarPopover,
	showMenuPopover,
} from "../../__tests__/helpers/ui/shown-popover.js";
import Popover from "./Popover.svelte";

describe(Popover, () => {
	it("holds what it is given", () => {
		expect(showMenuPopover()).toHaveTextContent("Fetch all remotes");
	});

	it.each([undefined, "menu", "panel", "bar"] as const)(
		"sits on the raised surface, as variant %s",
		(variant) => {
			expect(showMenuPopover(variant)).toHaveClass("bg-surface-raised");
		},
	);

	it.each([undefined, "menu", "panel"] as const)(
		"casts the large shadow of everything that opens over the app, as variant %s",
		(variant) => {
			expect(showMenuPopover(variant)).toHaveClass("shadow-lg");
		},
	);

	it.each([undefined, "menu", "panel"] as const)(
		"fades in as it opens, as variant %s",
		(variant) => {
			expect(showMenuPopover(variant)).toHaveClass("animate-appear");
		},
	);

	it("is there at once as a bar, whose field takes the keys as it opens", () => {
		expect(showMenuPopover("bar")).not.toHaveClass("animate-appear");
	});

	it("casts the medium shadow as a bar, since it floats on the content it acts on", () => {
		const bar = showMenuPopover("bar");

		expect(bar).toHaveClass("shadow-md");
		expect(bar).not.toHaveClass("shadow-lg");
	});

	describe("as the frame of a field it holds", () => {
		beforeEach(() => {
			document.documentElement.style.setProperty(
				"--color-border-control",
				"rgb(4, 5, 6)",
			);
		});

		afterEach(() => {
			document.documentElement.style.removeProperty("--color-border-control");
		});

		it("steps its edge up to a control's while the field has the focus", () => {
			const frame = showBarPopover();

			screen.getByRole("textbox", { name: "Find" }).focus();

			expect(getComputedStyle(frame).borderColor).toBe("rgb(4, 5, 6)");
		});

		it("rests its edge while the field does not have the focus", () => {
			expect(getComputedStyle(showBarPopover()).borderColor).not.toBe(
				"rgb(4, 5, 6)",
			);
		});
	});
});
