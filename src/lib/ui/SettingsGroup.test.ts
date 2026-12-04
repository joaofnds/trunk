import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import SettingsGroup from "./SettingsGroup.svelte";

const rows = createRawSnippet(() => ({
	render: () => "<div><div>First</div><div>Second</div></div>",
}));

describe("SettingsGroup", () => {
	it("names its rows with its title", () => {
		render(SettingsGroup, { props: { title: "This Mac", children: rows } });

		expect(screen.getByRole("group", { name: "This Mac" })).toHaveTextContent(
			"FirstSecond",
		);
	});

	it("draws no caption without a title", () => {
		render(SettingsGroup, { props: { children: rows } });

		expect(screen.queryByRole("heading")).toBeNull();
	});

	it("sets its rows on the inset well, ruled between them", () => {
		render(SettingsGroup, { props: { children: rows } });

		expect(screen.getByText("First").parentElement?.parentElement).toHaveClass(
			"divide-y",
			"border-border",
			"bg-surface",
			"rounded",
		);
	});
});
