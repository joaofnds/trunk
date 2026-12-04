import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import SettingRow from "./SettingRow.svelte";

const detail = createRawSnippet(() => ({
	render: () => "<span>What it does</span>",
}));
const control = createRawSnippet(() => ({
	render: () => "<span>Switch</span>",
}));
const leading = createRawSnippet(() => ({
	render: () => "<span>Glyph</span>",
}));

describe("SettingRow", () => {
	it("sets its label in the strong text with its detail under it, muted", () => {
		render(SettingRow, { props: { label: "Share", detail } });

		expect(screen.getByText("Share")).toHaveClass("text-text-strong");
		expect(screen.getByText("What it does").parentElement).toHaveClass(
			"text-text-muted",
		);
	});

	it("draws its control after its text, at the trailing edge", () => {
		const { container } = render(SettingRow, {
			props: { label: "Share", control },
		});

		expect(container).toHaveTextContent(/Share\s*Switch/);
	});

	it("draws a leading glyph before its label", () => {
		const { container } = render(SettingRow, {
			props: { label: "Share", leading },
		});

		expect(container).toHaveTextContent(/Glyph\s*Share/);
	});
});
