import { describe, expect, it } from "vitest";
import { looseScrollers } from "./loose-scrollers.js";

describe(looseScrollers, () => {
	it.each([
		[".pane { overflow: auto; }", ".pane"],
		[".pane { overflow-y: scroll; }", ".pane"],
		[".pane { overflow: hidden auto; }", ".pane"],
		[".pane { position: static; overflow: auto; }", ".pane"],
		[
			"@container (width < 10em) { .pane .list { overflow-x: auto; } }",
			".pane .list",
		],
		[
			".pane { position: relative; } .pane .list { overflow: auto; }",
			".pane .list",
		],
	])("finds the scroller nothing positions in %s", (css, selector) => {
		expect(looseScrollers(css)).toEqual([selector]);
	});

	it.each([
		".pane { position: relative; overflow: auto; }",
		".pane { position: sticky; overflow-x: auto; }",
		".pane { position: relative; } @container (width < 10em) { .pane { overflow-x: auto; } }",
		".pop { position: fixed; } .pop.tall { overflow-y: auto; }",
		".pane { overflow: hidden; }",
		".pane { overflow: clip; overflow-wrap: anywhere; }",
	])("leaves %s", (css) => {
		expect(looseScrollers(css)).toEqual([]);
	});
});
