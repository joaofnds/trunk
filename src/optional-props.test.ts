import { describe, expect, it } from "vitest";
import { importingRow } from "./__tests__/helpers/markup-guards/importing-row.js";
import { needlessOptions } from "./__tests__/helpers/markup-guards/optional-props.js";
import {
	components,
	sourceOf,
} from "./__tests__/helpers/markup-guards/source-files.js";

const ROW = `<script lang="ts">
interface Props {
	label: string;
	tone?: string;
}
const { label, tone = "plain" }: Props = $props();
</script>
{label}{tone}`;

describe("needlessOptions", () => {
	it.each([
		['<Row label="a" tone="loud" />', "an attribute"],
		['<Row label="a" {tone} />', "a shorthand"],
		['<Row label="a" bind:tone />', "a binding"],
		['<Row label="a">{#snippet tone()}{/snippet}</Row>', "a snippet"],
	])("names an option every drawing gives, as in %s", (markup) => {
		const sources = new Map([
			["Row.svelte", ROW],
			["List.svelte", importingRow(markup)],
		]);

		expect(needlessOptions(sources)).toEqual([
			"Row.svelte is always given tone",
		]);
	});

	it("names an option no drawing gives", () => {
		const sources = new Map([
			["Row.svelte", ROW],
			["List.svelte", importingRow('<Row label="a" />')],
		]);

		expect(needlessOptions(sources)).toEqual([
			"Row.svelte is never given tone",
		]);
	});

	it.each([
		["where they are taken apart", "const { tone }: { tone?: string }"],
		[
			"in an alias beside the attributes they add to",
			"type Props = HTMLAttributes & { tone?: string };\nconst { tone }: Props",
		],
	])("reads props typed %s", (_, typed) => {
		const sources = new Map([
			["Row.svelte", `<script lang="ts">${typed} = $props();</script>`],
			["List.svelte", importingRow("<Row />")],
		]);

		expect(needlessOptions(sources)).toEqual([
			"Row.svelte is never given tone",
		]);
	});

	it("leaves out an option that some drawings give", () => {
		const sources = new Map([
			["Row.svelte", ROW],
			[
				"List.svelte",
				importingRow('<Row label="a" /><Row label="b" tone="loud" />'),
			],
		]);

		expect(needlessOptions(sources)).toEqual([]);
	});

	it("counts what stands between the tags as the children", () => {
		const sources = new Map([
			[
				"Row.svelte",
				'<script lang="ts">\ninterface Props { children?: Snippet }\nconst { children }: Props = $props();\n</script>',
			],
			["List.svelte", importingRow("<Row>text</Row>")],
		]);

		expect(needlessOptions(sources)).toEqual([
			"Row.svelte is always given children",
		]);
	});

	it("tells nothing of a component drawn with a spread, which can give any", () => {
		const sources = new Map([
			["Row.svelte", ROW],
			["List.svelte", importingRow("<Row {...row} />")],
		]);

		expect(needlessOptions(sources)).toEqual([]);
	});

	it("follows the import to the one of two components with a name", () => {
		const sources = new Map([
			["files/Row.svelte", ROW],
			["graph/Row.svelte", ROW],
			["graph/List.svelte", importingRow('<Row label="a" />')],
		]);

		expect(needlessOptions(sources)).toEqual([
			"graph/Row.svelte is never given tone",
		]);
	});

	it("finds a component a lazy view hands to its children by name", () => {
		const sources = new Map([
			["panels/Row.svelte", ROW],
			[
				"List.svelte",
				'<Lazy>{#snippet children(Row)}<Row label="a" />{/snippet}</Lazy>',
			],
		]);

		expect(needlessOptions(sources)).toEqual([
			"panels/Row.svelte is never given tone",
		]);
	});
});

describe("the components", () => {
	it("leave no prop optional that every drawing gives or that none does", () => {
		const shipped = components.filter((file) => !file.startsWith("__tests__/"));
		const sources = new Map(shipped.map((file) => [file, sourceOf(file)]));

		expect(needlessOptions(sources)).toEqual([]);
	});
});
