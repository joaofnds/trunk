import { describe, expect, it } from "vitest";
import type { FontFamily } from "../command-replies.js";
import { createFontFinder } from "./font-finder.js";

const INSTALLED: readonly FontFamily[] = [
	{ name: "Berkeley Mono", monospace: true },
	{ name: "Charter", monospace: false },
	{ name: "Inter", monospace: false },
	{ name: "Menlo", monospace: true },
	{ name: "PT Mono", monospace: true },
	{ name: "PT Serif", monospace: false },
];

describe(createFontFinder, () => {
	it("lists the default and then every family, before anything is typed", () => {
		const find = createFontFinder("interface", undefined, INSTALLED);

		expect(find("")).toEqual([
			{ label: "Default", family: undefined },
			{ label: "Berkeley Mono", family: "Berkeley Mono" },
			{ label: "Charter", family: "Charter" },
			{ label: "Inter", family: "Inter" },
			{ label: "Menlo", family: "Menlo" },
			{ label: "PT Mono", family: "PT Mono" },
			{ label: "PT Serif", family: "PT Serif" },
		]);
	});

	it("leads with the font in use, and lists it once", () => {
		expect(labels("interface", "Inter", "")).toEqual([
			"Inter",
			"Default",
			"Berkeley Mono",
			"Charter",
			"Menlo",
			"PT Mono",
			"PT Serif",
		]);
	});

	it("keeps the font in use on the list when it is not installed", () => {
		expect(labels("interface", "Gone Sans", "gone")).toEqual(["Gone Sans"]);
	});

	it("calls the text font's default what it is, the interface's font", () => {
		expect(labels("text", undefined, "same")).toEqual(["Same as interface"]);
	});

	it("lists the monospace families first for the monospace font", () => {
		expect(labels("monospace", undefined, "")).toEqual([
			"Default",
			"Berkeley Mono",
			"Menlo",
			"PT Mono",
			"Charter",
			"Inter",
			"PT Serif",
		]);
	});

	it.each([
		{ query: "CHARTER", found: ["Charter"] },
		{ query: "mono pt", found: ["PT Mono"] },
		{ query: "  inter ", found: ["Inter"] },
		{ query: "helvetica", found: [] },
	])(
		"finds the families with every word of “$query” in their name",
		({ query, found }) => {
			expect(labels("interface", undefined, query)).toEqual(found);
		},
	);

	it("puts the closest name first", () => {
		const find = createFontFinder("interface", undefined, [
			{ name: "Printer Sans", monospace: false },
			{ name: "Inter", monospace: false },
		]);

		expect(find("inter").map(({ label }) => label)).toEqual([
			"Inter",
			"Printer Sans",
		]);
	});

	it("finds a monospace family before another it matches as closely", () => {
		expect(labels("monospace", undefined, "pt")).toEqual([
			"PT Mono",
			"PT Serif",
		]);
	});

	describe("when the installed families are not known", () => {
		it("offers the name as it is typed", () => {
			const find = createFontFinder("monospace", undefined, []);

			expect(find(" Fira Code ")).toEqual([
				{ label: "Fira Code", family: "Fira Code" },
			]);
		});

		it("lists the font in use and the default before anything is typed", () => {
			const find = createFontFinder("monospace", "Fira Code", []);

			expect(find("")).toEqual([
				{ label: "Fira Code", family: "Fira Code" },
				{ label: "Default", family: undefined },
			]);
		});
	});
});

function labels(
	role: Parameters<typeof createFontFinder>[0],
	current: string | undefined,
	query: string,
): string[] {
	return createFontFinder(
		role,
		current,
		INSTALLED,
	)(query).map(({ label }) => label);
}
