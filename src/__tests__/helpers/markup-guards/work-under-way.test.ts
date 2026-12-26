import { describe, expect, it } from "vitest";
import { spinningKeyframes, underWayLabels } from "./work-under-way.js";

describe(spinningKeyframes, () => {
	it.each([
		[
			"<style>\n@keyframes turn {\n\tto {\n\t\ttransform: rotate(360deg);\n\t}\n}\n</style>",
			["turn"],
		],
		[
			"@keyframes whirl { from { rotate: 0deg; } to { rotate: 1turn; } }",
			["whirl"],
		],
	])("finds the spin a stylesheet keys in %s", (source, offences) => {
		expect(spinningKeyframes(source)).toEqual(offences);
	});

	it("leaves keyframes that fade rather than turn", () => {
		const flash =
			"@keyframes flash {\n\t0% {\n\t\tbackground-color: var(--color-hunk-flash);\n\t}\n}";

		expect(spinningKeyframes(flash)).toEqual([]);
	});
});

describe(underWayLabels, () => {
	it("finds a Button whose label says its work is under way", () => {
		expect(
			underWayLabels('<Button>\n{saving ? "Saving…" : "Save"}\n</Button>'),
		).toEqual(["Button at line 1"]);
	});

	it("leaves a Button whose label names a dialog it opens", () => {
		expect(
			underWayLabels('<Button>{review ? "Review and Save…" : "Save"}</Button>'),
		).toEqual([]);
	});
});
