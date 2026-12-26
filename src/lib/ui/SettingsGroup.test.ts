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

	it("draws no heading without a title", () => {
		render(SettingsGroup, { props: { children: rows } });

		expect(screen.queryByRole("heading")).toBeNull();
	});

	it("titles its rows in strong text", () => {
		render(SettingsGroup, { props: { title: "This Mac", children: rows } });

		expect(screen.getByRole("heading", { name: "This Mac" })).toHaveClass(
			"font-semibold",
			"text-text-strong",
		);
	});

	it("raises its rows above the surface around it", () => {
		render(SettingsGroup, { props: { children: rows } });

		expect(screen.getByText("First").parentElement?.parentElement).toHaveClass(
			"bg-surface-group",
		);
	});
});
