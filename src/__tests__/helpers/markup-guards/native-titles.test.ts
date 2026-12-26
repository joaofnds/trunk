import { describe, expect, it } from "vitest";
import { nativeTitles } from "./native-titles.js";

describe(nativeTitles, () => {
	it.each([
		['<span title="main">main</span>', ["<span> at line 1"]],
		["<b>\n<i {title}></i></b>", ["<i> at line 2"]],
		["<span data-tooltip={name}>{name}</span>", []],
		['<Dialog title="Settings" />', []],
	])("finds the browser's own tooltip in %s", (markup, offences) => {
		expect(nativeTitles(markup)).toEqual(offences);
	});
});
