import { describe, expect, it } from "vitest";
import { codeOf, cssOf } from "./frontend-sources.js";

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

describe(cssOf, () => {
	it("reads a component's styles on the lines they stand on", () => {
		const source =
			"<script>\nconst a = 1;\n</script>\n<p>b</p>\n<style>\n\t.c { color: red; }\n</style>\n";

		const css = cssOf("Row.svelte", { source });

		expect(css.trim()).toBe(".c { color: red; }");
		expect(css.split("\n").indexOf("\t.c { color: red; }")).toBe(5);
	});

	it("finds none in a component that has none", () => {
		expect(cssOf("Row.svelte", { source: "<p>a</p>" })).toBe("");
	});

	it("reads the whole of a stylesheet", () => {
		expect(cssOf("app.css", { source: ".a { color: red; }" })).toBe(
			".a { color: red; }",
		);
	});

	it.each(["app.css", "Row.svelte"])(
		"leaves the comments of %s out",
		(path) => {
			const source = "<style>/* .old {} */.new {}</style>";

			const css = cssOf(path, { source });

			expect(css).toContain(".new {}");
			expect(css).not.toContain(".old");
		},
	);
});
