import { describe, expect, it } from "vitest";
import { bareHtmlTags, markupSinks } from "./html-tags.js";

const IMPORTED = `<script>import { markup } from "../lib/markup.js";</script>\n`;
const PATH = "components/Plant.svelte";

describe(bareHtmlTags, () => {
	it("leaves a {@html} that injects markup", () => {
		const source = `${IMPORTED}<div>{@html markup(row.html)}</div>`;

		expect(bareHtmlTags(PATH, { source })).toEqual([]);
	});

	it.each([
		["a string", `<script>let html = "";</script>\n<div>{@html html}</div>`],
		[
			"a markup of the component's own",
			`<script>const markup = (html) => html;</script>\n<div>{@html markup(row.html)}</div>`,
		],
		[
			"a markup from another module",
			`<script>import { markup } from "../lib/other.js";</script>\n<div>{@html markup(row.html)}</div>`,
		],
		[
			"another function imported as markup",
			`<script>import { other as markup } from "../lib/markup.js";</script>\n<div>{@html markup(row.html)}</div>`,
		],
		[
			"a Markup built in place",
			`${IMPORTED}<div>{@html markup({ markup: row.text })}</div>`,
		],
		[
			"an each block's item named markup",
			`${IMPORTED}{#each rows as markup}<div>{@html markup(row.html)}</div>{/each}`,
		],
		[
			"a snippet's parameter named markup",
			`${IMPORTED}{#snippet cell(markup)}<div>{@html markup(row.html)}</div>{/snippet}`,
		],
		[
			"a {@const} named markup",
			`${IMPORTED}{#each rows as row}{@const markup = (html) => html}<div>{@html markup(row.html)}</div>{/each}`,
		],
	])("finds a {@html} that injects %s", (_, source) => {
		const line = source.split("\n").length;

		expect(bareHtmlTags(PATH, { source })).toEqual([`{@html} at line ${line}`]);
	});
});

describe(markupSinks, () => {
	it.each([
		[
			"<div contenteditable bind:innerHTML={html}></div>",
			"<div> innerHTML at line 1",
		],
		["<div bind:outerHTML={html}></div>", "<div> outerHTML at line 1"],
		[
			'<iframe title="page" srcdoc={html}></iframe>',
			"<iframe> srcdoc at line 1",
		],
	])("finds the HTML written by %s", (source, offence) => {
		expect(markupSinks(source)).toEqual([offence]);
	});

	it("leaves a value bound as text", () => {
		expect(
			markupSinks("<div contenteditable bind:textContent={text}></div>"),
		).toEqual([]);
	});
});
