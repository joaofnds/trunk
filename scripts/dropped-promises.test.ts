import { describe, expect, it } from "vitest";
import { droppedPromises } from "./dropped-promises.js";
import { sourcesUnder } from "./frontend-sources.js";

const SAVING = `export async function save(): Promise<void> {}
export class Draft {
	async keep(): Promise<void> {}
}`;

describe("droppedPromises", () => {
	it.each(["save();", "draft.keep();"])(
		"names a promise a component drops, as in %s",
		(statement) => {
			const sources = new Map([
				["saving.ts", SAVING],
				[
					"Field.svelte",
					`<script lang="ts">
import { type Draft, save } from "./saving.js";

const { draft }: { draft: Draft } = $props();

function press() {
	${statement}
}
</script>
<button onclick={press}>Save</button>`,
				],
			]);

			expect(droppedPromises(sources)).toEqual([`Field.svelte: ${statement}`]);
		},
	);
});

describe("the components", () => {
	it("drop no promise without saying so", () => {
		expect(droppedPromises(sourcesUnder("src"))).toEqual([]);
	});
});
