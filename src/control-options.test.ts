import { readFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
	optionsTaken,
	rowOf,
	unsaid,
} from "./__tests__/helpers/markup-guards/control-options.js";
import {
	components,
	sourceOf,
} from "./__tests__/helpers/markup-guards/source-files.js";

const CONTROL = `<script lang="ts">
let { size = "md", "aria-label": name, value = $bindable(), children, ...rest }: Props = $props();
let { other } = elsewhere();
</script>`;

const documented = readFileSync(
	resolve(process.cwd(), "docs/design-system.md"),
	"utf8",
);

const controls = components
	.filter((file) => file.startsWith("lib/ui/"))
	.filter((file) => !/\/(?:Catalog\.svelte|catalog\/.*)$/.test(file))
	.map((file) => ({ file, control: basename(file, ".svelte") }));

describe("a control's options", () => {
	it("are the props it takes by name, apart from what it holds", () => {
		expect(optionsTaken(CONTROL)).toEqual(["size", "aria-label", "value"]);
	});

	it("are unsaid where its row names them as plain words alone", () => {
		const row =
			"| `Dial` | `size`: a size. Its value, and `tone={1}`. | A dial. |";

		expect(unsaid(["size", "tone", "value"], row)).toEqual(["value"]);
	});

	it.each(controls)(
		"are all in the row of $control in docs/design-system.md",
		({ file, control }) => {
			const row = rowOf(control, documented);

			expect(row).toBeDefined();
			expect(unsaid(optionsTaken(sourceOf(file)), String(row))).toEqual([]);
		},
	);
});
