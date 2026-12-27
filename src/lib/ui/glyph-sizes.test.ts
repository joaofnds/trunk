import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import GlyphHolders from "../../__tests__/helpers/ui/glyph-holders.svelte";

describe("a glyph that names no size", () => {
	it.each([
		["Button", "14"],
		["RowAction", "14"],
		["GutterGrip", "14"],
		["Chip", "12"],
		["StatusPill", "12"],
		["Banner", "14"],
	])("is drawn by %s at %s pixels", (holder, size) => {
		render(GlyphHolders);

		const glyph = screen.getByTestId(holder).querySelector("svg");

		expect(glyph).toHaveAttribute("width", size);
	});
});
