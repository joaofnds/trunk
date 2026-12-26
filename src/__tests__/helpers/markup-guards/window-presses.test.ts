import { describe, expect, it } from "vitest";
import { windowPresses } from "./window-presses.js";

describe(windowPresses, () => {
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
});
