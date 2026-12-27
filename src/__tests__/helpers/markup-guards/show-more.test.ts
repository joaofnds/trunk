import { describe, expect, it } from "vitest";
import { handDrawnShowMore } from "./show-more.js";

describe(handDrawnShowMore, () => {
	it.each([
		[
			'<LinkButton onclick={fold}>{open ? "Show less" : "Show more"}</LinkButton>',
			['"Show less" at line 1', '"Show more" at line 1'],
		],
		[
			"<div>\n\t<button>Show 3 more</button>\n</div>",
			['"Show 3 more" at line 2'],
		],
		["<Button>{`Show fewer lines`}</Button>", ['"Show fewer lines" at line 1']],
		[
			'<script>\nconst label = $derived(open ? "Show fewer lines" : rest);\n</script>\n<Button>{label}</Button>',
			['"Show fewer lines" at line 2'],
		],
	])("finds the offer worded in %s", (source, offences) => {
		expect(handDrawnShowMore(source)).toEqual(offences);
	});

	it.each([
		"<ShowMore bind:open />",
		'<ShowMore bind:open more="Show 15 more lines" less="Show fewer lines" />',
		"<LinkButton>Show all</LinkButton>",
		"<Button>Show the file</Button>",
	])("leaves %s", (source) => {
		expect(handDrawnShowMore(source)).toEqual([]);
	});
});
