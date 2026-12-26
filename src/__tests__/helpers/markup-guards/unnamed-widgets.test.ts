import { describe, expect, it } from "vitest";
import { unnamedWidgets } from "./unnamed-widgets.js";

describe(unnamedWidgets, () => {
	it.each([
		['<div role="tree">rows</div>', "<div> at line 1"],
		["<div role={flat ? 'listbox' : 'group'}>rows</div>", "<div> at line 1"],
		['<Popover role="dialog">form</Popover>', "<Popover> at line 1"],
	])("finds %s, a widget with no name", (markup, offence) => {
		expect(unnamedWidgets(markup)).toEqual([offence]);
	});

	it.each([
		'<div role="tree" aria-label="Changed files">rows</div>',
		'<div role="listbox" aria-labelledby={heading}>rows</div>',
		'<div role="tablist" {...rest}>tabs</div>',
		'<div role="option">main</div>',
	])(
		"leaves %s, which has a name or takes it from its caller or its text",
		(markup) => {
			expect(unnamedWidgets(markup)).toEqual([]);
		},
	);
});
