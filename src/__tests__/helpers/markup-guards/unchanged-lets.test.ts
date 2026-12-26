import { describe, expect, it } from "vitest";
import { unchangedLets } from "./unchanged-lets.js";

describe(unchangedLets, () => {
	it.each([
		{
			declared: "props",
			script: "let { label }: Props = $props();",
			markup: "{label}",
		},
		{
			declared: "a derived value",
			script: "let shown = $derived(open && ready);",
			markup: "{shown}",
		},
		{
			declared: "state edited in place",
			script: "let seen = $state<string[]>([]); seen.push(name);",
			markup: "{seen.length}",
		},
	])("finds $declared nothing assigns to", ({ script, markup }) => {
		expect(
			unchangedLets(`<script lang="ts">\n${script}\n</script>\n${markup}`),
		).toHaveLength(1);
	});

	it("says which names, and on which line", () => {
		const source = `<script lang="ts">
const { depth }: Props = $props();
let indent = $derived(depth * 2);
</script>`;

		expect(unchangedLets(source)).toEqual(["3: let indent"]);
	});

	it.each([
		{
			declared: "state the script assigns",
			script: "let open = $state(false); const show = () => { open = true; };",
			markup: "",
		},
		{
			declared: "state the markup assigns",
			script: "let open = $state(false);",
			markup: "<Fold onclick={() => (open = !open)} />",
		},
		{
			declared: "a counter",
			script: "let turns = 0; turns += 1;",
			markup: "",
		},
		{
			declared: "a counter stepped in place",
			script: "let turns = 0; turns++;",
			markup: "",
		},
		{
			declared: "an element the markup binds",
			script: "let field = $state<HTMLElement>();",
			markup: "<div bind:this={field}></div>",
		},
		{
			declared: "a prop the parent binds",
			script: 'let { label, value = $bindable("") }: Props = $props();',
			markup: "{label}{value}",
		},
		{
			declared: "names of which one changes",
			script: "let [first, last] = ends(); last = first;",
			markup: "",
		},
		{
			declared: "a name taken from a pattern",
			script: "let first = null; ({ first } = ends());",
			markup: "",
		},
		{
			declared: "a value to come",
			script: "let opener: HTMLElement;",
			markup: "",
		},
	])("leaves $declared", ({ script, markup }) => {
		expect(
			unchangedLets(`<script lang="ts">\n${script}\n</script>\n${markup}`),
		).toEqual([]);
	});
});
