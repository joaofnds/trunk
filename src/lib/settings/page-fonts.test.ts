import { describe, expect, it } from "vitest";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";

const SANS =
	'-apple-system, BlinkMacSystemFont, "SF Pro", "Helvetica Neue", "Segoe UI", sans-serif';
const MONO =
	'"JetBrains Mono", ui-monospace, "SF Mono", Menlo, Consolas, monospace';

function families() {
	const page = getComputedStyle(document.documentElement);
	const listed = (name: string) =>
		page.getPropertyValue(name).replaceAll(/\s+/g, " ");

	return {
		interface: listed("--font-sans"),
		text: listed("--font-prose"),
		monospace: listed("--font-mono"),
	};
}

describe("setPageFonts", () => {
	it("draws the defaults until a font is chosen", async () => {
		await drawPageIn({});

		expect(families()).toEqual({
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

		expect(families()).toEqual({
			interface: `"Inter", ${SANS}`,
			text: `"Charter", "Inter", ${SANS}`,
			monospace: `"Hack", ${MONO}`,
		});
	});

	it("draws text in the interface font until text has one of its own", async () => {
		await drawPageIn({ interface: "Inter" });

		expect(families().text).toBe(`"Inter", ${SANS}`);
	});

	it("goes back to the default for a font no longer chosen", async () => {
		await drawPageIn({ interface: "Inter", monospace: "Hack" });

		await drawPageIn({ monospace: "Hack" });

		expect(families()).toEqual({
			interface: SANS,
			text: SANS,
			monospace: `"Hack", ${MONO}`,
		});
	});

	it("draws a font whose name holds a quote and a backslash", async () => {
		await drawPageIn({ interface: 'A "B" \\C' });

		expect(families().interface).toBe(`"A \\"B\\" \\\\C", ${SANS}`);
	});
});
