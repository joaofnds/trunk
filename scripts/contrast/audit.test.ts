import { describe, expect, it } from "vitest";
import { aa, aaa, apart, audit, graphic, type Section } from "./audit.js";
import { Palette } from "./palette.js";

const PALETTE = new Palette(`
	--black: oklch(0 0 0);
	--white: oklch(1 0 0);
	--gray: oklch(0.56 0 0);
	--opacity-dimmed: 0.5;
`);

function outcome(...checks: Section["checks"]) {
	return audit([{ title: "Chip", checks }], PALETTE);
}

describe("audit", () => {
	it("counts no miss where every pair reaches its target", () => {
		const { missed, report } = outcome(
			aaa("label", { ink: "--white", on: ["--black"] }),
		);

		expect(missed).toBe(0);
		expect(report("missed")).toBe("ALL TARGETS MET");
	});

	it("names each pair that misses, under its section", () => {
		const { missed, report } = outcome(
			aaa("label", { ink: "--white", on: ["--black"] }),
			aaa("faint label", { ink: "--gray", on: ["--black"] }),
		);

		expect(missed).toBe(1);
		expect(report("missed")).toBe(
			"== Chip ==\n  !!  4.49 FAIL (>=7) faint label\n\n1 TARGET(S) MISSED",
		);
	});

	it("lists the pairs that pass when asked for all", () => {
		const { report } = outcome(
			aaa("label", { ink: "--white", on: ["--black"] }),
			graphic("dot", { ink: "--gray", on: ["--black"] }),
		);

		expect(report("all")).toBe(
			"== Chip ==\n  OK  21.00 AAA  (>=7) label\n  OK  4.49 non-text (>=3) dot\n\nALL TARGETS MET",
		);
	});

	it("measures an ink against every layer painted under it", () => {
		const { missed } = outcome(
			aaa("on white", { ink: "--white", on: ["--black", "--white"] }),
		);

		expect(missed).toBe(1);
	});

	it("lets the surface through a translucent ink", () => {
		const ink = "color-mix(in oklch, var(--white) 50%, transparent)";

		expect(outcome(aa("half", { ink, on: ["--black"] })).report("all")).toBe(
			outcome(
				aa("half", {
					ink: "--white",
					on: ["--black"],
					opacity: "--opacity-dimmed",
				}),
			).report("all"),
		);
	});

	it("measures how far one stack of fills stands from another", () => {
		const { report } = outcome(
			apart("mark", {
				fill: ["--black", "--white"],
				beside: ["--black"],
				target: 2,
			}),
		);

		expect(report("all")).toContain("OK  21.00 non-text (>=2) mark");
	});
});
