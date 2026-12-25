import { describe, expect, it } from "vitest";
import { codeOf } from "./frontend-sources.js";

describe(codeOf, () => {
	it("reads the scripts of a component", () => {
		const source =
			'<script module lang="ts">const a = 1;</script>\n<script lang="ts">const b = 2;</script>\n<p>c</p>';

		expect(codeOf("Row.svelte", { source })).toBe("const a = 1;\nconst b = 2;");
	});

	it("reads past a closing bracket in the component's type parameter", () => {
		const source =
			'<script lang="ts" generics="View extends Component<never>">const a = 1;</script>';

		expect(codeOf("Lazy.svelte", { source })).toBe("const a = 1;");
	});

	it("reads the whole of any other file", () => {
		expect(codeOf("row.ts", { source: "const a = 1;" })).toBe("const a = 1;");
	});
});
