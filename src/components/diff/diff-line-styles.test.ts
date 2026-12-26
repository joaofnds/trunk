import { readFileSync } from "node:fs";
import { render, screen } from "@testing-library/svelte";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import DiffLine from "../../__tests__/helpers/diff/diff-line.svelte";
import DiffLineText from "./DiffLineText.svelte";

describe(DiffLineText, () => {
	const styles = document.createElement("style");

	beforeAll(() => {
		const palette = readFileSync("src/tokens.css", "utf8");
		const syntax = readFileSync("src/lib/diff/syntax-colors.css", "utf8");
		styles.textContent = palette + syntax;
		document.head.prepend(styles);
	});
	afterAll(() => styles.remove());

	it.each([
		{ origin: "Add", fill: "--color-diff-word-add-bg" },
		{ origin: "Delete", fill: "--color-diff-word-delete-bg" },
	] as const)(
		"keeps syntax colors across a continuous $origin highlight",
		({ origin, fill }) => {
			const line = {
				origin,
				content: "const author ",
				old_lineno: null,
				new_lineno: null,
				spans: [
					{ start: 0, end: 5, syntax_class: "syn-keyword", emphasized: true },
					{ start: 5, end: 6, syntax_class: "", emphasized: true },
					{ start: 6, end: 12, syntax_class: "syn-variable", emphasized: true },
					{ start: 12, end: 13, syntax_class: "", emphasized: true },
				],
				pairing: { kind: "unknown" as const },
			};

			const { container } = render(DiffLine, { props: { line } });
			container.style.backgroundColor = `var(${fill})`;
			const [space, trailing] = screen.getAllByText("·");
			const tokens = [
				screen.getByText("const"),
				space,
				screen.getByText("author"),
				trailing,
			].map((element) => getComputedStyle(element));
			const theme = getComputedStyle(document.documentElement);

			expect(tokens.map((token) => token.color)).toEqual([
				theme.getPropertyValue("--color-word-syn-keyword"),
				theme.getPropertyValue("--color-diff-text"),
				theme.getPropertyValue("--color-word-syn-variable"),
				theme.getPropertyValue("--color-diff-text"),
			]);
			expect(new Set(tokens.map((token) => token.borderRadius))).toEqual(
				new Set(["0px"]),
			);
			expect(new Set(tokens.map((token) => token.backgroundColor))).toEqual(
				new Set([getComputedStyle(container).backgroundColor]),
			);
		},
	);
});
