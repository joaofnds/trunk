import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";

describe(codeFile, () => {
	it("keeps the code of a component on its own lines", () => {
		const source = '<p>a</p>\n<script lang="ts">\nopen();\n</script>';

		const { code } = codeFile("Page.svelte", { source });

		expect(code.text.split("\n").at(2)).toBe("open();");
	});

	it("reads a handler written inside another as part of it", () => {
		const source = "<button onclick={() => run(() => stop(1), 2)}>x</button>";

		const { code } = codeFile("Page.svelte", { source });

		expect(code.statements.map((statement) => statement.getText())).toEqual([
			"() => run(() => stop(1), 2);",
		]);
	});
});
