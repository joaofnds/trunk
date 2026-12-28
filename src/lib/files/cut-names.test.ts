import { describe, expect, it } from "vitest";
import { stubTextWidth } from "../../__tests__/helpers/text-canvas.js";
import type { TextFont } from "../text-measure.js";
import { cutNames } from "./cut-names.js";

const FONT: TextFont = { family: "sans", weight: "regular", step: "callout" };

const LONG = "Breadcrumb.svelte";
const LONGER = "BreadcrumbTrail.svelte";
const SHORT = "Bar.ts";

const WHOLE_LONG = { head: LONG, tail: "" };
const CUT = { head: "Bre", tail: "elte" };

describe(cutNames, () => {
	it.each([
		{
			outcome: "keeps a name whole while it fits",
			names: [LONG],
			room: stubTextWidth(LONG),
			drawn: [WHOLE_LONG],
		},
		{
			outcome: "cuts the middle out of a name that does not fit",
			names: [LONG],
			room: stubTextWidth("Bre…elte"),
			drawn: [CUT],
		},
		{
			outcome: "gives two names that are both too long the same room",
			names: [LONG, LONGER],
			room: 2 * stubTextWidth("Bre…elte"),
			drawn: [CUT, CUT],
		},
		{
			outcome: "gives a long name the room a short one leaves",
			names: [LONG, SHORT],
			room: stubTextWidth("Bre…elte") + stubTextWidth(SHORT),
			drawn: [CUT, { head: SHORT, tail: "" }],
		},
		{
			outcome: "keeps two names whole while they fit side by side",
			names: [LONG, LONGER],
			room: stubTextWidth(LONG) + stubTextWidth(LONGER),
			drawn: [WHOLE_LONG, { head: LONGER, tail: "" }],
		},
	])("$outcome", ({ names, room, drawn }) => {
		const shown = cutNames(
			names.map((text) => ({ text, font: FONT })),
			room,
		);

		expect(shown).toMatchObject(drawn.map((cut) => ({ cut })));
	});
});
