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
		render(SettingRow, { props: { label: "Share", detail, control } });

		expect(screen.getByText("Share")).toHaveClass("text-text-strong");
		expect(screen.getByText("What it does").parentElement).toHaveClass(
			"text-text-muted",
		);
	});

	it("reads its control after its text", () => {
		const { container } = render(SettingRow, {
			props: { label: "Share", control },
		});

		expect(container).toHaveTextContent(/Share\s*Switch/);
	});

	it("reads its status after its label and its control", () => {
		const status = createRawSnippet(() => ({
			render: () => "<span>Sharing is on.</span>",
		}));

		const { container } = render(SettingRow, {
			props: { label: "Share", detail, control, status },
		});

		expect(container).toHaveTextContent(
			/Share\s*What it does\s*Switch\s*Sharing is on\./,
		);
	});

	it("reads a leading glyph before its label", () => {
		const { container } = render(SettingRow, {
			props: { label: "Share", leading, control },
		});

		expect(container).toHaveTextContent(/Glyph\s*Share/);
	});

	it("pads only above and below, leaving its inset from the edges to the group", () => {
		const { container } = render(SettingRow, {
			props: { label: "Share", control },
		});

		expect(container.firstElementChild).toHaveClass("py-3");
		expect(container.firstElementChild?.className).not.toMatch(/\b(?:mx|px)-/);
	});
});
