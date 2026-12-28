import { describe, expect, it } from "vitest";
import { repeatingTooltips } from "./repeating-tooltips.js";

describe(repeatingTooltips, () => {
	it.each([
		"<b data-tooltip={name}>{name}</b>",
		"<b data-tooltip={branch.name}><X /> {branch.name}</b>",
		"<Row tooltip={name}>{name}</Row>",
	])("finds a tooltip that repeats the words it stands on in %s", (markup) => {
		expect(repeatingTooltips(markup)).toEqual([
			`<${markup.slice(1, markup.indexOf(" "))}> at line 1`,
		]);
	});

	it.each([
		'<b data-tooltip={name} data-tooltip-shows="when-cut">{name}</b>',
		'<Row tooltip={name} data-tooltip-shows="when-cut">{name}</Row>',
		"<b data-tooltip={path}>{name}</b>",
		"<b data-tooltip={name}><X /></b>",
		'<b data-tooltip="Copy {name}">{name}</b>',
		'<b data-tooltip={name}><i class="sr-only">{name}</i></b>',
		'<b data-tooltip="Why">{name}</b>',
		"<b>{name}</b>",
	])("leaves %s alone", (markup) => {
		expect(repeatingTooltips(markup)).toEqual([]);
	});
});
