import { describe, expect, it } from "vitest";
import { utilityRules } from "./utility-rules.js";

describe(utilityRules, () => {
	it.each([
		".box { padding: var(--space-2) 0; }",
		".box { display: flex; color: var(--color-text); z-index: 2; opacity: 0; }",
		".box { background: var(--color-bg); box-shadow: var(--shadow-hairline); }",
		".box { border-bottom: 1px solid var(--color-border); }",
		".box { flex: 1 1 0; align-items: start; }",
		".box { font-size: var(--text-small); }",
		".box { font-size: var(--text-small); line-height: var(--text-small--line-height); }",
	])("finds that utilities say the whole of %s", (rule) => {
		expect(utilityRules(`<style>${rule}</style>`)).toEqual([".box"]);
	});

	it.each([
		".box { display: flex; width: calc(3 * var(--u)); }",
		".box { border-bottom: 1px dotted var(--color-border); }",
		".box { font-size: var(--text-small); line-height: var(--text-body--line-height); }",
		".box { line-height: var(--text-small--line-height); }",
		".box:hover { display: flex; }",
		".list > .box { display: flex; }",
		".box { display: flex; &:hover { display: grid; } }",
		"@container (width < 10em) { .box { display: none; } }",
	])("leaves %s, which needs a rule", (rule) => {
		expect(utilityRules(`<style>${rule}</style>`)).toEqual([]);
	});
});
