import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
	accentStateClasses,
	accentStateRules,
} from "./__tests__/helpers/markup-guards/accent-states.js";
import { boxlessTooltips } from "./__tests__/helpers/markup-guards/boxless-tooltips.js";
import { caretColors } from "./__tests__/helpers/markup-guards/caret-colors.js";
import {
	classOffences,
	numbersALayer,
} from "./__tests__/helpers/markup-guards/class-offences.js";
import { disabledFades } from "./__tests__/helpers/markup-guards/disabled-fades.js";
import { disabledText } from "./__tests__/helpers/markup-guards/disabled-text.js";
import {
	handDrawnFolds,
	offScaleGlyphs,
	typedSymbols,
} from "./__tests__/helpers/markup-guards/icons.js";
import { lateStatusRegions } from "./__tests__/helpers/markup-guards/late-status-regions.js";
import { nativeTitles } from "./__tests__/helpers/markup-guards/native-titles.js";
import {
	oneEdgeClasses,
	oneEdgeRules,
} from "./__tests__/helpers/markup-guards/one-edge-bars.js";
import { raisedShadows } from "./__tests__/helpers/markup-guards/raised-shadows.js";
import { rawControls } from "./__tests__/helpers/markup-guards/raw-controls.js";
import { resetRepeats } from "./__tests__/helpers/markup-guards/reset-repeats.js";
import {
	restyledPrimitives,
	unlayeredRestyles,
} from "./__tests__/helpers/markup-guards/restyled-primitives.js";
import {
	callers,
	components,
	root,
	sourceOf,
	stylesheets,
	stylesOf,
} from "./__tests__/helpers/markup-guards/source-files.js";
import { staticStyleDirectives } from "./__tests__/helpers/markup-guards/static-styles.js";
import { textareasOnLabelLeading } from "./__tests__/helpers/markup-guards/textarea-leading.js";
import { utility } from "./__tests__/helpers/markup-guards/theme-utilities.js";
import {
	movesWithoutReducedForm,
	ungatedTransitions,
} from "./__tests__/helpers/markup-guards/ungated-motion.js";
import { unnamedWidgets } from "./__tests__/helpers/markup-guards/unnamed-widgets.js";
import { utilityRules } from "./__tests__/helpers/markup-guards/utility-rules.js";
import {
	layeredInForeignObjects,
	type Read,
	readSource,
} from "./__tests__/helpers/markup-guards/webkit-layers.js";
import { windowPresses } from "./__tests__/helpers/markup-guards/window-presses.js";
import {
	spinningKeyframes,
	underWayLabels,
} from "./__tests__/helpers/markup-guards/work-under-way.js";

describe("markup classes", () => {
	it("finds a textarea on a text step with no leading", () => {
		expect(
			textareasOnLabelLeading(
				'<textarea class="text-callout"></textarea>\n<textarea class="text-callout leading-normal"></textarea>\n<textarea class="field"></textarea>',
			),
		).toEqual(["<textarea> at line 1"]);
	});

	it.each(components)(
		"%s gives a textarea on a text step a leading of its own (docs/design-system.md, Tokens)",
		(file) => {
			expect(textareasOnLabelLeading(sourceOf(file))).toEqual([]);
		},
	);

	it("generates a utility the theme maps", () => {
		expect(
			["flex", "p-2", "text-body", "text-text-muted", "h-control"].map(utility),
		).toEqual([true, true, true, true, true]);
	});

	it("generates nothing for a step the reset removed", () => {
		expect(
			["p-7", "text-sm", "bg-white", "rounded-md", "shadow-xl"].map(utility),
		).toEqual([false, false, false, false, false]);
	});

	it.each(["z-10", "z-1000", "-z-10", "hover:z-50"])(
		"finds %s, a layer known only by its number",
		(word) => {
			expect(numbersALayer(word)).toBe(true);
		},
	);

	it.each(["z-0", "z-1", "-z-1", "z-toast"])("leaves %s", (word) => {
		expect(numbersALayer(word)).toBe(false);
	});

	it.each(components)(
		"%s names only utilities or classes a stylesheet, script or test vouches for (docs/design-system.md, Tokens)",
		(file) => {
			expect(classOffences(join(root, file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s puts a static value in a stylesheet rule, not a style directive (docs/design-system.md, Guards)",
		(file) => {
			expect(staticStyleDirectives(join(root, file))).toEqual([]);
		},
	);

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

	// Something else on the same element sets the same property: a rule outside a
	// layer, which a utility loses to, or in `Row` a utility, which it only ties.
	const SETTLED: Record<string, readonly string[]> = {
		"components/diff/CodeLine.svelte": [".diff-line-add", ".diff-line-delete"],
		"components/diff/DiffLineText.svelte": [".word-add", ".word-delete"],
		"components/diff/RenderedBlock.svelte": [".markdown-body"],
		"components/review/ThreadExcerpt.svelte": [".diff-content"],
		"components/review/ThreadReplies.svelte": [".thread-reply-text"],
		"components/review/ThreadRoot.svelte": [
			".comment-card-text",
			".comment-card-text-dim",
		],
		"lib/ui/Row.svelte": [".row-wrap-actions"],
	};

	it.each(components)(
		"%s writes a rule only for what a utility cannot say (docs/design-system.md, Primitives)",
		(file) => {
			expect(utilityRules(sourceOf(file))).toEqual(SETTLED[file] ?? []);
		},
	);

	it("finds a raw <button> inside a block", () => {
		expect(
			rawControls("<div>\n{#if open}\n<button>Go</button>\n{/if}\n</div>"),
		).toEqual(["<button> at line 3"]);
	});

	it.each([
		['<div role="button">Go</div>', '<div role="button"> at line 1'],
		['<div role="tab">Files</div>', '<div role="tab"> at line 1'],
		[
			"<span role={pressable ? 'button' : undefined}>Go</span>",
			'<span role="button"> at line 1',
		],
		[
			'<script>const role = "button";</script>\n<div {role}>Go</div>',
			'<div role="button"> at line 2',
		],
		[
			'<svelte:element this="a" role="tab">Files</svelte:element>',
			'<svelte:element role="tab"> at line 1',
		],
		[
			'<svelte:element this="button">Go</svelte:element>',
			'<svelte:element this="button"> at line 1',
		],
		[
			"<svelte:element this={href ? 'a' : 'button'}>Go</svelte:element>",
			'<svelte:element this="button"> at line 1',
		],
		["<summary>More</summary>", "<summary> at line 1"],
		[
			'<svelte:element this="summary">More</svelte:element>',
			'<svelte:element this="summary"> at line 1',
		],
	])("finds %s, a control drawn outside a primitive", (markup, offence) => {
		expect(rawControls(markup)).toEqual([offence]);
	});

	it.each([
		["<div role={role}>Go</div>", "<div role={…}> at line 1"],
		[
			'<script>const role = $derived(on ? "button" : undefined);</script>\n<div {role}>Go</div>',
			"<div role={…}> at line 2",
		],
		[
			"<svelte:element this={tag}>Go</svelte:element>",
			"<svelte:element this={…}> at line 1",
		],
		[
			'<script>let tag = "button";</script>\n<svelte:element this={tag}>Go</svelte:element>',
			"<svelte:element this={…}> at line 2",
		],
	])("finds %s, which can be a control for all it shows", (markup, offence) => {
		expect(rawControls(markup)).toEqual([offence]);
	});

	it.each([
		["<textarea></textarea>", "<textarea> at line 1"],
		["<input>", "<input> at line 1"],
		['<input type="text">', '<input type="text"> at line 1'],
		['<input type="search">', '<input type="search"> at line 1'],
		[
			"<input type={masked ? 'password' : 'text'}>",
			'<input type="password"> at line 1',
		],
		["<input type={kind}>", "<input type={…}> at line 1"],
		["<input type>", '<input type=""> at line 1'],
		['<input type="">', '<input type=""> at line 1'],
		['<input type="Text">', '<input type="Text"> at line 1'],
		['<input type="number">', '<input type="number"> at line 1'],
		['<input type="date">', '<input type="date"> at line 1'],
		['<input type="submit">', '<input type="submit"> at line 1'],
		['<input type="frob">', '<input type="frob"> at line 1'],
		[
			'<svelte:element this="textarea"></svelte:element>',
			'<svelte:element this="textarea"> at line 1',
		],
		[
			'<svelte:element this="input"></svelte:element>',
			'<svelte:element this="input"> at line 1',
		],
		['<input type="checkbox">', '<input type="checkbox"> at line 1'],
		['<input type="RADIO">', '<input type="RADIO"> at line 1'],
		['<input type="range">', '<input type="range"> at line 1'],
		[
			'<svelte:element this="input" type="checkbox"></svelte:element>',
			'<svelte:element this="input"> at line 1',
		],
		['<progress value="40" max="100"></progress>', "<progress> at line 1"],
		["<details><p>More</p></details>", "<details> at line 1"],
		["<select><option>Pick</option></select>", "<select> at line 1"],
		[
			'<svelte:element this="progress"></svelte:element>',
			'<svelte:element this="progress"> at line 1',
		],
	])(
		"finds %s, a field or button drawn outside a primitive",
		(markup, offence) => {
			expect(rawControls(markup)).toEqual([offence]);
		},
	);

	it.each([
		'<div role="menu"></div>',
		'<svelte:element this="div"></svelte:element>',
		"<Row role={role} />",
		'<input type="hidden">',
		"<TextField />",
		'<Progress value={40} label="Update download" />',
		'<Disclosure label="More" />',
	])("leaves %s, which is no control", (markup) => {
		expect(rawControls(markup)).toEqual([]);
	});

	it("lists the controls in the order the file writes them", () => {
		expect(
			rawControls(
				'<svelte:element this="button"></svelte:element>\n<button>Go</button>',
			),
		).toEqual([
			'<svelte:element this="button"> at line 1',
			"<button> at line 2",
		]);
	});

	it.each(callers)(
		"%s draws a control through a primitive from src/lib/ui, not a raw <button>, text field, role or <svelte:element> (docs/design-system.md, Primitives)",
		(file) => {
			expect(rawControls(sourceOf(file))).toEqual([]);
		},
	);

	it.each([
		[
			"<style>\n.a > :global(textarea) { color: red; }\n</style>",
			".a > :global(textarea) sets color at line 2",
		],
		[
			"<style>\n.a :global(input) {\n\tfont-size: 1px;\n\tline-height: 2;\n}\n</style>",
			[
				".a :global(input) sets font-size at line 2",
				".a :global(input) sets line-height at line 2",
			],
		],
		[
			"<style>\n.a > :global(textarea)::placeholder { opacity: 1; }\n</style>",
			".a > :global(textarea)::placeholder sets opacity at line 2",
		],
		[
			"<style>\n@media (forced-colors: none) {\n\t.a > :global(textarea[data-p]) { caret-color: red; }\n}\n</style>",
			".a > :global(textarea[data-p]) sets caret-color at line 3",
		],
		[
			"<style>\n.a > :global(button) { box-shadow: none; }\n</style>",
			".a > :global(button) sets box-shadow at line 2",
		],
	])(
		"finds %s, a rule restyling what a primitive draws",
		(markup, offences) => {
			expect(restyledPrimitives(markup)).toEqual([offences].flat());
		},
	);

	it.each([
		"<style>\n.a > :global(textarea) { max-height: 60vh; grid-area: 1 / 1; padding: 0; }\n</style>",
		"<style>\n.a:has(:global(input)) { color: red; }\n</style>",
		"<style>\n.a :global(p) { color: red; }\n</style>",
		"<style>\n.a { color: red; }\n</style>",
		"<p>No style</p>",
	])("leaves %s, which places a box or styles its own", (markup) => {
		expect(restyledPrimitives(markup)).toEqual([]);
	});

	it.each(callers)(
		"%s places and sizes a primitive's element but leaves how it looks to the primitive (docs/design-system.md, Primitives)",
		(file) => {
			expect(restyledPrimitives(sourceOf(file))).toEqual([]);
		},
	);

	it.each([
		[
			"input::placeholder,\ntextarea::placeholder {\n\topacity: 1;\n}",
			"input::placeholder, textarea::placeholder sets opacity at line 1",
		],
		[
			"@media (forced-colors: none) {\n\ttextarea { font-size: 1px; }\n}",
			"textarea sets font-size at line 2",
		],
	])(
		"finds %s, a global rule outside a layer restyling what a primitive draws",
		(css, offence) => {
			expect(unlayeredRestyles(css)).toEqual([offence]);
		},
	);

	it.each([
		"@layer base {\n\tinput::placeholder { color: red; }\n}",
		":where(.a :not(input, textarea))::selection { color: red; }",
		'.md li input[type="checkbox"] { margin-right: 1px; }',
		'.md li:has(> input[type="checkbox"]) { list-style: none; }',
		".a { color: red; }",
	])(
		"leaves %s, a default under the utilities or no primitive's look",
		(css) => {
			expect(unlayeredRestyles(css)).toEqual([]);
		},
	);

	it.each(stylesheets)(
		"%s styles a primitive's element only from a layer, under the primitive's utilities (docs/design-system.md, Primitives)",
		(file) => {
			expect(unlayeredRestyles(sourceOf(file))).toEqual([]);
		},
	);

	describe("inside a foreignObject", () => {
		const SCRATCH = join(root, "Scratch.svelte");
		const LABEL = join(root, "lib/ui/Label.svelte");
		const reading =
			(sources: Record<string, string>): Read =>
			(file) =>
				sources[file] ?? readSource(file);
		const inFrame = (markup: string, script = "", style = "") =>
			layeredInForeignObjects(
				SCRATCH,
				reading({
					[SCRATCH]: `<script>${script}</script><svg><foreignObject>${markup}</foreignObject></svg><style>${style}</style>`,
				}),
			);

		it.each([
			['<span class="opacity-50"></span>', "opacity-50 on <span>"],
			['<span class="animate-pulse"></span>', "animate-pulse on <span>"],
			["<span class:relative={on}></span>", "class:relative on <span>"],
			['<span style:transform="scale(2)"></span>', "style:transform on <span>"],
			["<span style:opacity={o}></span>", "style:opacity on <span>"],
			['<span style="top: 50%; opacity: 50%"></span>', "style on <span>"],
			['<span style="color: red; {extra}"></span>', "style={…} on <span>"],
			["<span class={c}></span>", "class={…} on <span>"],
			["<span transition:fade></span>", "transition:fade on <span>"],
			["<span in:fly></span>", "in:fly on <span>"],
			[
				'<svelte:element this="span" class="relative" />',
				"relative on <svelte:element>",
			],
			['<g opacity="0.5"></g>', "opacity= on <g>"],
		])("finds %s", (markup, offence) => {
			expect(inFrame(markup)).toEqual([`${offence} at Scratch.svelte:1`]);
		});

		it("finds a class the component's own stylesheet gives a layer", () => {
			expect(
				inFrame(
					'<span class="dim"></span>',
					"",
					".dim:hover { opacity: 0.5; }",
				),
			).toEqual(["dim on <span> at Scratch.svelte:1"]);
		});

		it("finds a layer on the frame itself", () => {
			expect(
				layeredInForeignObjects(
					SCRATCH,
					reading({
						[SCRATCH]:
							'<svg><foreignObject class="opacity-50"></foreignObject></svg>',
					}),
				),
			).toEqual(["opacity-50 on <foreignObject> at Scratch.svelte:1"]);
		});

		it("reads a component placed there whole", () => {
			expect(
				layeredInForeignObjects(
					SCRATCH,
					reading({
						[SCRATCH]:
							'<script>import Label from "./lib/ui/Label.svelte";</script><svg><foreignObject><Label /></foreignObject></svg>',
						[LABEL]: '<div>\n<span class="relative"></span></div>',
					}),
				),
			).toEqual(["relative on <span> at lib/ui/Label.svelte:2"]);
		});

		it("finds a component it cannot read", () => {
			expect(
				inFrame("<Icon />", 'import Icon from "@lucide/svelte/icons/tag";'),
			).toEqual([
				"<Icon> at Scratch.svelte:1, a component this guard cannot read",
			]);
		});

		it.each([
			'<span class="block overflow-hidden shadow-lg z-10"></span>',
			'<span style="position: static; transform: none; opacity: 1"></span>',
			'<span class="opacity-100 isolation-auto"></span>',
			'<span style:color={c} style:transform="none"></span>',
			'<script>import HitArea from "./lib/ui/HitArea.svelte";</script><svg><foreignObject><HitArea aria-label="a" shape="pill" /></foreignObject></svg>',
		])("leaves %s, which paints in place", (markup) => {
			const source = markup.startsWith("<script>")
				? markup
				: `<svg><foreignObject>${markup}</foreignObject></svg>`;
			expect(
				layeredInForeignObjects(SCRATCH, reading({ [SCRATCH]: source })),
			).toEqual([]);
		});

		it("leaves a layer outside every foreignObject", () => {
			expect(
				layeredInForeignObjects(
					SCRATCH,
					reading({
						[SCRATCH]:
							'<svg class="opacity-50"><g opacity="0.5"><foreignObject><span></span></foreignObject></g></svg><span class="relative"></span>',
					}),
				),
			).toEqual([]);
		});
	});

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

	it.each([
		['<div class="rounded shadow-lg">', ["shadow-lg at line 1"]],
		[
			'<script>\nconst PANEL = "border shadow-md";\n</script>',
			["shadow-md at line 2"],
		],
		[
			"<style>\n.menu {\n\tbox-shadow: var(--shadow-md);\n}\n</style>",
			["var(--shadow-md) at line 3"],
		],
		[
			"<style>\n.panel {\n\tbox-shadow: var(--shadow-2);\n}\n</style>",
			["var(--shadow-2) at line 3"],
		],
	])("finds the raised shadow drawn by hand in %s", (source, offences) => {
		expect(raisedShadows(source)).toEqual(offences);
	});

	it.each([
		'<Popover role="menu" />',
		'<div class="shadow-sm shadow-hairline shadow-field">',
		"<!-- a shadow-lg once drew this -->",
		"<style>\n/* var(--shadow-md) */\n.bar { box-shadow: var(--shadow-sm); }\n</style>",
	])("leaves %s, which raises nothing over the app", (source) => {
		expect(raisedShadows(source)).toEqual([]);
	});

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

	it.each([
		[
			".row { box-shadow: inset 2px 0 0 var(--color-accent); }",
			["inset 2px 0 var(--color-accent) at line 1"],
		],
		[
			".tab {\n\tbox-shadow:\n\t\tinset 0 -1px 0 var(--color-border),\n\t\tinset 0 -2px 0 var(--color-warning);\n}",
			["inset 0 -2px var(--color-warning) at line 4"],
		],
		[
			".list { box-shadow: inset 2px 0 var(--color-accent); }",
			["inset 2px 0 var(--color-accent) at line 1"],
		],
		[
			'<div style:box-shadow="inset 3px 0 0 {isMerge ? "var(--color-banner-warning-border)" : "var(--color-banner-info-border)"}"></div>',
			[
				'inset 3px 0 {isMerge ? "var(--color-banner-warning-border)" : "var(--color-banner-info-border)"} at line 1',
			],
		],
		[
			".row-focused {\n\tborder-left: 2px solid var(--color-accent-alt);\n}",
			["border-left var(--color-accent-alt) at line 2"],
		],
		[
			".added { border-inline-start-color: var(--color-success); }",
			["border-inline-start-color var(--color-success) at line 1"],
		],
	])("finds the one-edge bar a stylesheet draws in %s", (source, offences) => {
		expect(oneEdgeRules(source)).toEqual(offences);
	});

	it.each([
		".field { box-shadow: inset 0 0 0 1px var(--color-accent); }",
		".bar { box-shadow: inset 0 -1px 0 var(--color-border); }",
		".card { box-shadow: 0 1px 2px var(--color-backdrop); }",
		".row { outline: 2px solid var(--color-accent); }",
		".pill { border: 1px solid var(--color-accent-border); }",
		".cell { border-left: 1px solid var(--color-border); }",
		".range {\n\tbox-shadow:\n\t\tinset 1px 0 0 var(--color-accent-border),\n\t\tinset -1px 0 0 var(--color-accent-border);\n}",
		".range-first {\n\tbox-shadow:\n\t\tinset 1px 0 0 var(--color-accent-border),\n\t\tinset -1px 0 0 var(--color-accent-border),\n\t\tinset 0 1px 0 var(--color-accent-border);\n}",
	])("leaves %s, which marks no state along one edge", (source) => {
		expect(oneEdgeRules(source)).toEqual([]);
	});

	it.each([
		[
			'<button class="border-b-2 border-transparent aria-selected:border-accent">Tab</button>',
			["<button> border-b-2 border-accent at line 1"],
		],
		[
			'<script>\nconst ROW = "border-l-2 border-warning";\n</script>\n\n<div class={ROW}></div>',
			["<div> border-l-2 border-warning at line 5"],
		],
		[
			'<div class="border-l" class:border-accent={on}></div>',
			["<div> border-l border-accent at line 1"],
		],
	])("finds the one-edge bar markup draws in %s", (source, offences) => {
		expect(oneEdgeClasses(source)).toEqual(offences);
	});

	it.each([
		'<div class="border border-accent"></div>',
		'<div class="border-b border-border"></div>',
		'<div class="ring-1 ring-inset ring-warning"></div>',
	])("leaves %s, which marks no state along one edge", (source) => {
		expect(oneEdgeClasses(source)).toEqual([]);
	});

	const DIFF_RAILS = [
		"inset 3px 0 var(--color-diff-add)",
		"inset 3px 0 var(--color-diff-delete)",
		"border-left-color var(--color-diff-add)",
		"border-left-color var(--color-diff-delete)",
	];

	it.each([...components, ...stylesheets])(
		"%s marks a state across the whole box, never with a bar along one edge (docs/design-system.md, Principles)",
		(file) => {
			const source = sourceOf(file);

			const offences = [
				...oneEdgeRules(source),
				...(file.endsWith(".svelte") ? oneEdgeClasses(source) : []),
			].filter(
				(offence) => !DIFF_RAILS.some((rail) => offence.startsWith(rail)),
			);

			expect(offences).toEqual([]);
		},
	);

	it.each([
		[
			'<button class="hover:bg-accent hover:text-on-accent">Item</button>',
			[
				"<button> hover:bg-accent at line 1",
				"<button> hover:text-on-accent at line 1",
			],
		],
		[
			'<script>\nconst PRESSED = "enabled:aria-pressed:bg-accent-bg";\n</script>\n\n<button class={PRESSED}></button>',
			["<button> enabled:aria-pressed:bg-accent-bg at line 5"],
		],
		[
			'<div role="option" class="aria-selected:border-accent-border"></div>',
			["<div> aria-selected:border-accent-border at line 1"],
		],
	])(
		"finds the accent markup paints a hover or a selection in %s",
		(source, offences) => {
			expect(accentStateClasses(source)).toEqual(offences);
		},
	);

	it.each([
		'<button class="focus-visible:outline-accent hover:bg-hover"></button>',
		'<span class="text-accent"></span>',
		'<button class="hover:text-text-strong aria-selected:bg-selected-row"></button>',
	])("leaves %s, which keeps the accent off hover and selection", (source) => {
		expect(accentStateClasses(source)).toEqual([]);
	});

	it.each([
		[
			".item:hover { background: var(--color-accent); }",
			[".item:hover var(--color-accent) at line 1"],
		],
		[
			'.row[aria-selected="true"] {\n\tcolor: var(--color-accent-strong);\n}',
			['.row[aria-selected="true"] var(--color-accent-strong) at line 2'],
		],
		[
			".diff-line.in-selection::before { background: var(--color-accent-bg); }",
			[".diff-line.in-selection::before var(--color-accent-bg) at line 1"],
		],
		[
			".card-cursor {\n\tborder-color: var(--color-accent);\n}",
			[".card-cursor var(--color-accent) at line 2"],
		],
	])(
		"finds the accent a stylesheet paints a hover or a selection in %s",
		(source, offences) => {
			expect(accentStateRules(source)).toEqual(offences);
		},
	);

	it.each([
		".item:focus-visible { outline: 2px solid var(--color-accent); }",
		".radio[data-checked] { border-color: var(--color-accent); }",
		".find-match { background-color: var(--color-accent); }",
	])("leaves %s, which keeps the accent off hover and selection", (source) => {
		expect(accentStateRules(source)).toEqual([]);
	});

	const ACCENT_AT_REST: Record<string, readonly string[]> = {
		"lib/ui/Button.svelte": ["<button> hover:bg-accent-strong"],
		"lib/ui/Chip.svelte": ["<button> hover:bg-chip-accent-bg-hover"],
	};

	it.each([...components, ...stylesheets])(
		"%s paints hover and selection in neutral steps, never in the accent (docs/design-system.md, Principles)",
		(file) => {
			const source = sourceOf(file);
			const allowed = ACCENT_AT_REST[file] ?? [];

			const offences = [
				...accentStateRules(stylesOf(file)),
				...(file.endsWith(".svelte") ? accentStateClasses(source) : []),
			].filter((offence) => !allowed.some((own) => offence.startsWith(own)));

			expect(offences).toEqual([]);
		},
	);

	it.each(components)(
		"%s draws an icon from lucide, never a symbol typed as text (docs/design-system.md, Principles)",
		(file) => {
			expect(typedSymbols(sourceOf(file))).toEqual([]);
		},
	);

	it("colors a thread's state through threadToneColor, never by naming the state's token (docs/design-system.md, Tokens)", () => {
		const naming = components.filter((file) =>
			/-thread-(?:open|addressed|done|dismissed|stale)\b/.test(sourceOf(file)),
		);

		expect(naming).toEqual([]);
	});

	const OFF_SCALE_ROLES: Record<string, readonly string[]> = {
		// The graph's ref pill sets its label at the caption step and lays out
		// its width from ICON_WIDTH in src/lib/graph/graph-constants.ts, so its glyph
		// moves with that layout, not with the scale.
		"components/graph/RefPillFullName.svelte": ["<RefIcon size={10}>"],
		"components/graph/RefPillList.svelte": ["<RefIcon size={10}>"],
	};

	it.each(components)(
		"%s draws its glyphs at 12, 14 or 16 with lucide's own stroke (docs/design-system.md, Principles)",
		(file) => {
			const allowed = OFF_SCALE_ROLES[file] ?? [];

			const offences = offScaleGlyphs(sourceOf(file)).filter(
				(offence) => !allowed.some((role) => offence.startsWith(role)),
			);

			expect(offences).toEqual([]);
		},
	);

	it.each(callers)(
		"%s takes a surface that floats from Popover rather than raising one itself (docs/design-system.md, Primitives)",
		(file) => {
			expect(raisedShadows(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components.filter((file) => file !== "lib/ui/FoldChevron.svelte"))(
		"%s leads a fold with FoldChevron rather than swapping chevrons itself (docs/design-system.md, Principles)",
		(file) => {
			expect(handDrawnFolds(sourceOf(file))).toEqual([]);
		},
	);

	it.each([...components, ...stylesheets.filter((file) => file !== "app.css")])(
		"%s turns the app's spinner rather than keying a spin of its own (docs/design-system.md, Principles)",
		(file) => {
			expect(spinningKeyframes(stylesOf(file))).toEqual([]);
		},
	);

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

	it.each(components)(
		"%s holds a running button with busy rather than swapping its label (docs/design-system.md, Principles)",
		(file) => {
			expect(underWayLabels(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s greys a disabled control rather than fading it (docs/design-system.md, Principles)",
		(file) => {
			expect(disabledFades(join(root, file))).toEqual([]);
		},
	);

	const KEPT_FROM_THE_RESET: Record<string, readonly string[]> = {
		"lib/ui/Disclosure.svelte": ["list-none"],
	};

	it.each(components)(
		"%s sets no margin, padding, border or list marker to the nothing the reset leaves (docs/design-system.md, Tokens)",
		(file) => {
			const kept = KEPT_FROM_THE_RESET[file] ?? [];

			expect(
				resetRepeats(join(root, file)).filter((word) => !kept.includes(word)),
			).toEqual([]);
		},
	);

	it.each([
		['<b class="text-text-disabled">3</b>', "<b> at line 1"],
		["<b class:text-text-disabled={!on}>3</b>", "<b> at line 1"],
		["<b class={on ? 'p-2' : 'text-text-disabled'}>3</b>", "<b> at line 1"],
	])("finds %s, live text in the disabled color", (markup, offence) => {
		expect(disabledText(markup)).toEqual([offence]);
	});

	it.each([
		'<b class="text-text-disabled" aria-hidden="true">·</b>',
		'<b class="disabled:text-text-disabled">3</b>',
		'<b class="text-text-subtle">3</b>',
	])("leaves %s, which is no text to read or is disabled", (markup) => {
		expect(disabledText(markup)).toEqual([]);
	});

	it.each(callers)(
		"%s keeps the disabled color for a disabled control (docs/design-system.md, Principles)",
		(file) => {
			expect(disabledText(sourceOf(file))).toEqual([]);
		},
	);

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

	it.each(components)(
		"%s names each widget a screen reader announces by its name (docs/design-system.md, Guards)",
		(file) => {
			expect(unnamedWidgets(sourceOf(file))).toEqual([]);
		},
	);

	it.each([
		['{#if busy}<p role="status">Saving…</p>{/if}', "<p> at line 1"],
		['{#if found}\n<b aria-live="polite">{found}</b>{/if}', "<b> at line 2"],
		[
			'{#if busy}<StatusLine tone="busy">Saving…</StatusLine>{/if}',
			"<StatusLine> at line 1",
		],
		['{#each jobs as job}<p role="status">{job}</p>{/each}', "<p> at line 1"],
	])(
		"finds %s, a status region that arrives with its words",
		(markup, offence) => {
			expect(lateStatusRegions(markup)).toEqual([offence]);
		},
	);

	it.each([
		'<p role="status">{#if busy}Saving…{/if}</p>',
		'<StatusLine tone="on">Shared</StatusLine>',
		"{#if machine}<StatusLine {tone} children={said ? sentence : undefined} />{/if}",
		'{#if error}<p role="alert">{error}</p>{/if}',
	])(
		"leaves %s, which has its region before its words or is an alert",
		(markup) => {
			expect(lateStatusRegions(markup)).toEqual([]);
		},
	);

	it.each(components)(
		"%s keeps a status region mounted from before it has something to say, or a screen reader never reads it (docs/design-system.md, Guards)",
		(file) => {
			expect(lateStatusRegions(sourceOf(file))).toEqual([]);
		},
	);

	it.each([
		"<svelte:window onpointerdown={outside} />",
		"<svelte:window onpointerdowncapture={outside} />",
		"<svelte:document onmousedown={outside} />",
		"<svelte:body onclick={outside} />",
	])("finds %s, a surface closing itself on a press outside it", (markup) => {
		expect(windowPresses(markup)).toEqual([
			`${markup.slice(0, markup.indexOf(" "))}> at line 1`,
		]);
	});

	it.each([
		"<svelte:window onkeydown={press} onpointermove={drag} />",
		"<button onclick={open}>Open</button>",
	])("leaves %s, which hears no press outside it", (markup) => {
		expect(windowPresses(markup)).toEqual([]);
	});

	it.each(components)(
		"%s closes what it opens through dismissible and hears no press on the whole page (docs/design-system.md, Guards)",
		(file) => {
			expect(windowPresses(sourceOf(file))).toEqual([]);
		},
	);

	it.each([
		['<span title="main">main</span>', ["<span> at line 1"]],
		["<b>\n<i {title}></i></b>", ["<i> at line 2"]],
		["<span data-tooltip={name}>{name}</span>", []],
		['<Dialog title="Settings" />', []],
	])("finds the browser's own tooltip in %s", (markup, offences) => {
		expect(nativeTitles(markup)).toEqual(offences);
	});

	it.each(components)(
		"%s says it in the app's tooltip and never in the browser's (docs/design-system.md, Tooltips)",
		(file) => {
			expect(nativeTitles(sourceOf(file))).toEqual([]);
		},
	);

	it.each([
		['<b data-tooltip="Why" class="contents">x</b>', ["<b> at line 1"]],
		[
			'<b data-tooltip="Why" class={["contents", on && "p-1"]} />',
			["<b> at line 1"],
		],
		['<b data-tooltip="Why" class="inline-flex">x</b>', []],
		['<b data-tooltip="Why">x</b>', []],
		['<b class="contents">x</b>', []],
	])("finds a tooltip on an element with no box in %s", (markup, offences) => {
		expect(boxlessTooltips(markup)).toEqual(offences);
	});

	it.each(components)(
		"%s hangs a tooltip on an element that has a box, or it opens in the window's corner (docs/design-system.md, Tooltips)",
		(file) => {
			expect(boxlessTooltips(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s leaves a field's caret in its text color, which marks the focus without the accent (docs/design-system.md, Principles)",
		(file) => {
			expect(caretColors(join(root, file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s draws nothing inside a foreignObject that WebKit paints in a layer of its own, which a page zoom moves off its box",
		(file) => {
			expect(layeredInForeignObjects(join(root, file))).toEqual([]);
		},
	);

	it.each([
		[
			'<a class="opacity-0 transition-opacity"></a>',
			["opacity-0 transition-opacity at line 1"],
		],
		[
			'<script>\nconst LOOKS = {\n\ton: "transition-colors motion-reduce:transition-none",\n\toff: "transition",\n};\n</script>',
			["transition at line 4"],
		],
	])(
		"finds the class that moves whatever the user asked in %s",
		(source, offences) => {
			expect(ungatedTransitions(source)).toEqual(offences);
		},
	);

	it.each([
		'<a class="transition-colors motion-reduce:transition-none"></a>',
		"<div transition:fly={{ y: 8 }}></div>",
		"<style>.a { transition: none; }</style>",
		"<!-- a transition-colors once drew this -->",
	])("leaves %s, which holds still or is no class", (source) => {
		expect(ungatedTransitions(source)).toEqual([]);
	});

	it.each([
		[".a { transition: opacity var(--duration-fast); }", true],
		[".a { animation: flash var(--duration-fast); }", true],
		[
			".a { transition: opacity var(--duration-fast); }\n@media (prefers-reduced-motion: reduce) { .a { transition: none; } }",
			false,
		],
		[".a { transition: none; }", false],
		[".a { --transition: 1; }", false],
	])("reads whether %s forgets reduced motion", (css, forgets) => {
		expect(movesWithoutReducedForm(css)).toBe(forgets);
	});

	it.each(components)(
		"%s holds still for a user who asked for less motion (docs/design-system.md, Tokens)",
		(file) => {
			const source = sourceOf(file);

			expect(ungatedTransitions(source)).toEqual([]);
			expect(movesWithoutReducedForm(stylesOf(file))).toBe(false);
		},
	);

	it.each(stylesheets)(
		"%s holds still for a user who asked for less motion (docs/design-system.md, Tokens)",
		(file) => {
			expect(movesWithoutReducedForm(stylesOf(file))).toBe(false);
		},
	);
});
