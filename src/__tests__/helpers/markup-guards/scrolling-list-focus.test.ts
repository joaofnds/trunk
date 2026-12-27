import { describe, expect, it } from "vitest";
import { scrollingListFocus } from "./scrolling-list-focus.js";

describe(scrollingListFocus, () => {
	it.each([
		[
			'<div bind:this={list} role="listbox"><Row onfocus={() => list?.focus()} /></div>',
			"list?.focus()",
		],
		[
			'<script>let files; function take() { files.focus(); }</script><div role="tree" bind:this={files}></div>',
			"files.focus()",
		],
	])("finds the list %s scrolls as it takes the focus", (source, call) => {
		expect(scrollingListFocus(source)).toEqual([call]);
	});

	it.each([
		'<div bind:this={list} role="listbox"><Row onfocus={() => list?.focus({ preventScroll: true })} /></div>',
		"<input bind:this={field} /><button onclick={() => field.focus()}>Find</button>",
		'<div bind:this={list} role="listbox"></div><button onclick={() => playlist.focus()}>Play</button>',
	])("leaves %s", (source) => {
		expect(scrollingListFocus(source)).toEqual([]);
	});
});
