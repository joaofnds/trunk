import { describe, expect, it } from "vitest";
import {
	drawPageIn,
	pageFamilies,
} from "../../__tests__/helpers/page-fonts.js";
import { setPageFonts } from "./page-fonts.svelte.js";

const SANS =
	'-apple-system, BlinkMacSystemFont, "SF Pro", "Helvetica Neue", "Segoe UI", sans-serif';
const MONO =
	'"JetBrains Mono", ui-monospace, "SF Mono", Menlo, Consolas, monospace';

describe(setPageFonts, () => {
	it("draws the defaults until a font is chosen", async () => {
		await drawPageIn({});

		expect(pageFamilies()).toEqual({
			interface: SANS,
			text: SANS,
			monospace: MONO,
		});
	});

	it("draws each font chosen, and its default where it is not installed", async () => {
		await drawPageIn({
			interface: "Inter",
			text: "Charter",
			monospace: "Hack",
		});

		expect(pageFamilies()).toEqual({
			interface: `"Inter", ${SANS}`,
			text: `"Charter", "Inter", ${SANS}`,
			monospace: `"Hack", ${MONO}`,
		});
	});

	it("draws text in the interface font until text has one of its own", async () => {
		await drawPageIn({ interface: "Inter" });

		expect(pageFamilies().text).toBe(`"Inter", ${SANS}`);
	});

	it("goes back to the default for a font no longer chosen", async () => {
		await drawPageIn({ interface: "Inter", monospace: "Hack" });

		await drawPageIn({ monospace: "Hack" });

		expect(pageFamilies()).toEqual({
			interface: SANS,
			text: SANS,
			monospace: `"Hack", ${MONO}`,
		});
	});

	it("draws a font whose name holds a quote and a backslash", async () => {
		await drawPageIn({ interface: 'A "B" \\C' });

		expect(pageFamilies().interface).toBe(`"A \\"B\\" \\\\C", ${SANS}`);
	});
});
