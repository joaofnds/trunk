import { describe, expect, it } from "vitest";
import { rawControls } from "./raw-controls.js";

describe(rawControls, () => {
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
});
