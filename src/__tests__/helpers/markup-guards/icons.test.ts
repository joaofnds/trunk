import { describe, expect, it } from "vitest";
import { handDrawnFolds, offScaleGlyphs, typedSymbols } from "./icons.js";

describe(typedSymbols, () => {
	it.each([
		['<span>{open ? "▼" : "▶"}</span>', ['"▼" at line 1', '"▶" at line 1']],
		["<span>●</span>", ['"●" at line 1']],
		["<span>✓ Saved</span>", ['"✓" at line 1']],
		["<span>⚠</span>", ['"⚠" at line 1']],
		['<script>\nconst CARET = "◆";\n</script>', ['"◆" at line 2']],
		[
			'<style>\n.mark::before {\n\tcontent: "▸";\n}\n</style>',
			['"▸" at line 3'],
		],
	])("finds the symbol a component types in %s", (source, offences) => {
		expect(typedSymbols(source)).toEqual(offences);
	});

	it.each([
		"<!-- the ▶ the header drew -->",
		"<script>\n// the ▶ the header drew\n</script>",
		"<style>\n/* the ▶ the header drew */\n</style>",
		'<span aria-label="old → new">→</span>',
		"<span>{width} × {height} pixels</span>",
	])("leaves %s, which types no symbol", (source) => {
		expect(typedSymbols(source)).toEqual([]);
	});
});

describe(offScaleGlyphs, () => {
	it.each([
		["<ArrowUp size={11} />", ["<ArrowUp size={11}> at line 1"]],
		[
			'<div>\n\t<GitCommitHorizontal\n\t\tsize={13}\n\t\tclass="shrink-0"\n\t/>\n</div>',
			["<GitCommitHorizontal size={13}> at line 2"],
		],
		[
			"<MessageSquare size={12} strokeWidth={2.5} />",
			["<MessageSquare strokeWidth> at line 1"],
		],
	])("finds the glyph off the icon scale in %s", (source, offences) => {
		expect(offScaleGlyphs(source)).toEqual(offences);
	});

	it.each([
		"<X size={12} />",
		"<Check size={14} />",
		"<Settings2 size={16} />",
		'<Button size="sm">Save</Button>',
		"<StateGlyph {size} />",
		"<Avatar name={author} size={22} />",
	])("leaves %s, which keeps to the icon scale", (source) => {
		expect(offScaleGlyphs(source)).toEqual([]);
	});
});

describe(handDrawnFolds, () => {
	const CHEVRONS =
		'<script>\nimport ChevronDown from "@lucide/svelte/icons/chevron-down";\nimport ChevronRight from "@lucide/svelte/icons/chevron-right";\n</script>\n';

	it.each([
		[
			`${CHEVRONS}{#if open}\n\t<ChevronDown size={12} />\n{:else}\n\t<ChevronRight size={12} />\n{/if}`,
			["{#if} at line 5"],
		],
		[
			`${CHEVRONS}<span>\n{#if folded}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if}\n</span>`,
			["{#if} at line 6"],
		],
	])("finds the fold drawn by hand in %s", (source, offences) => {
		expect(handDrawnFolds(source)).toEqual(offences);
	});

	it.each([
		`${CHEVRONS}<FoldChevron {open} />`,
		`${CHEVRONS}{#if open}<ChevronDown size={12} />{/if}`,
		`${CHEVRONS}{#if ours}<ChevronLeft size={12} />{:else}<ChevronRight size={12} />{/if}`,
		"{#if open}<Down size={12} />{:else}<Right size={12} />{/if}",
	])("leaves %s, which draws no fold by hand", (source) => {
		expect(handDrawnFolds(source)).toEqual([]);
	});
});
