import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import DiffFileHeader from "./DiffFileHeader.svelte";

function header(collapsed: boolean) {
	render(DiffFileHeader, {
		props: {
			item: { kind: "file-header", path: "src/a.ts", oldPath: null, collapsed },
			ontoggle: () => {},
		},
	});
	return screen.getByRole("button", { name: "src/a.ts" });
}

describe("DiffFileHeader", () => {
	it("leads a folded file with the chevron the app's folding lists draw", () => {
		const chevron = header(true).querySelector("svg");

		expect(chevron).toHaveClass("lucide-chevron-right");
		expect(chevron).toHaveAttribute("width", "12");
	});

	it("points the chevron down while the file is open", () => {
		const chevron = header(false).querySelector("svg");

		expect(chevron).toHaveClass("lucide-chevron-down");
		expect(chevron).toHaveAttribute("width", "12");
	});
});
