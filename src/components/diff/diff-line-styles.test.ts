import { readFileSync } from "node:fs";
import { render } from "@testing-library/svelte";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import DiffLine from "../../__tests__/helpers/diff/diff-line.svelte";
import { shownElement } from "../../__tests__/helpers/diff/shown-element.js";
import {
	CHANGED_WORD,
	INVISIBLE,
	TRAILING_SPACE,
} from "../../__tests__/helpers/diff-parts.js";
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
			const words = Array.from(
				container.querySelectorAll(CHANGED_WORD),
				(word) => getComputedStyle(word),
			);
			const trailing = getComputedStyle(shownElement(TRAILING_SPACE));
			const glyphs = Array.from(
				container.querySelectorAll(INVISIBLE),
				(blank) => getComputedStyle(blank, "::before").color,
			);
			const theme = getComputedStyle(document.documentElement);

			expect([words[0]?.color, words[2]?.color]).toEqual([
				theme.getPropertyValue("--color-word-syn-keyword"),
				theme.getPropertyValue("--color-word-syn-variable"),
			]);
			expect(new Set(words.map((word) => word.borderRadius))).toEqual(
				new Set(["0px"]),
			);
			expect(new Set(words.map((word) => word.backgroundColor))).toEqual(
				new Set([getComputedStyle(container).backgroundColor]),
			);
			expect(glyphs).toEqual([
				theme.getPropertyValue("--color-diff-text"),
				theme.getPropertyValue("--color-diff-text"),
			]);
			expect(trailing.getPropertyValue("--color-trailing-ws-bg")).toBe(
				"transparent",
			);
		},
	);
});
