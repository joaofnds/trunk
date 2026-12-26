import { describe, expect, it } from "vitest";
import { framed, layeredIn } from "./framed-markup.js";
import { layeredInForeignObjects } from "./webkit-layers.js";

describe(layeredInForeignObjects, () => {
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
		expect(layeredIn(framed(markup))).toEqual([
			`${offence} at Scratch.svelte:1`,
		]);
	});

	it("finds a class the component's own stylesheet gives a layer", () => {
		const source = framed('<span class="dim"></span>', {
			style: ".dim:hover { opacity: 0.5; }",
		});

		expect(layeredIn(source)).toEqual(["dim on <span> at Scratch.svelte:1"]);
	});

	it("finds a layer on the frame itself", () => {
		const source =
			'<svg><foreignObject class="opacity-50"></foreignObject></svg>';

		expect(layeredIn(source)).toEqual([
			"opacity-50 on <foreignObject> at Scratch.svelte:1",
		]);
	});

	it("reads a component placed there whole", () => {
		const source = framed("<Label />", {
			script: 'import Label from "./lib/ui/Label.svelte";',
		});

		const layered = layeredIn(source, {
			"lib/ui/Label.svelte": '<div>\n<span class="relative"></span></div>',
		});

		expect(layered).toEqual(["relative on <span> at lib/ui/Label.svelte:2"]);
	});

	it("finds a component it cannot read", () => {
		const source = framed("<Icon />", {
			script: 'import Icon from "@lucide/svelte/icons/tag";',
		});

		expect(layeredIn(source)).toEqual([
			"<Icon> at Scratch.svelte:1, a component this guard cannot read",
		]);
	});

	it.each([
		'<span class="block overflow-hidden shadow-lg z-10"></span>',
		'<span style="position: static; transform: none; opacity: 1"></span>',
		'<span class="opacity-100 isolation-auto"></span>',
		'<span style:color={c} style:transform="none"></span>',
	])("leaves %s, which paints in place", (markup) => {
		expect(layeredIn(framed(markup))).toEqual([]);
	});

	it("leaves a component whose own markup paints in place", () => {
		const source = framed('<HitArea aria-label="a" shape="pill" />', {
			script: 'import HitArea from "./lib/ui/HitArea.svelte";',
		});

		expect(layeredIn(source)).toEqual([]);
	});

	it("leaves a layer outside every foreignObject", () => {
		const source =
			'<svg class="opacity-50"><g opacity="0.5"><foreignObject><span></span></foreignObject></g></svg><span class="relative"></span>';

		expect(layeredIn(source)).toEqual([]);
	});
});
