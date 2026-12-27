import { describe, expect, it } from "vitest";
import {
	handDrawnFolds,
	offScaleGlyphs,
	sizedInsideTheirOwner,
	typedSymbols,
	unsizedGlyphs,
} from "./icons.js";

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

describe(sizedInsideTheirOwner, () => {
	it.each([
		[
			'<Button icon aria-label="Close"><X size={14} /></Button>',
			["<X size> inside <Button> at line 1"],
		],
		[
			"<Chip>\n\t{#if ahead}<ArrowUp size={12} />{/if}\n</Chip>",
			["<ArrowUp size> inside <Chip> at line 2"],
		],
		[
			"<RowAction><look.Icon size={GLYPH} /></RowAction>",
			["<look.Icon size> inside <RowAction> at line 1"],
		],
		[
			"<Banner>{#snippet icon()}<X size={12} />{/snippet}Merging</Banner>",
			["<X size> inside <Banner> at line 1"],
		],
	])("finds the glyph sized again in %s", (source, offences) => {
		expect(sizedInsideTheirOwner(source)).toEqual(offences);
	});

	it.each([
		'<Button icon aria-label="Close"><X /></Button>',
		"<span><X size={12} /></span>",
		'<Button size="sm">Save</Button>',
		"<Chip><Avatar name={author} size={16} /></Chip>",
	])("leaves %s, which leaves the size to its owner", (source) => {
		expect(sizedInsideTheirOwner(source)).toEqual([]);
	});
});

describe(unsizedGlyphs, () => {
	const ICON = '<script>\nimport X from "@lucide/svelte/icons/x";\n</script>\n';

	it("finds a glyph no control sizes, which lucide draws at 24", () => {
		expect(unsizedGlyphs(`${ICON}<span><X /></span>`)).toEqual([
			"<X> at line 4",
		]);
	});

	it.each([
		`${ICON}<span><X size={12} /></span>`,
		`${ICON}<Button icon aria-label="Close"><X /></Button>`,
		'<script>\nimport X from "./X.svelte";\n</script>\n<X />',
	])("leaves %s", (source) => {
		expect(unsizedGlyphs(source)).toEqual([]);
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
