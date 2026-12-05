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

	it("titles its rows in the body step, strong", () => {
		render(SettingsGroup, { props: { title: "This Mac", children: rows } });

		expect(screen.getByRole("heading", { name: "This Mac" })).toHaveClass(
			"text-body",
			"font-semibold",
			"text-text-strong",
		);
	});

	it("sets its rows on a group raised above the surface around it, ruled between them", () => {
		render(SettingsGroup, { props: { children: rows } });

		expect(screen.getByText("First").parentElement?.parentElement).toHaveClass(
			"bg-surface-group",
			"divide-y",
			"border-border",
			"rounded",
		);
	});

	it("stands its rows in from its edges, so a rule between them stops where their text does", () => {
		render(SettingsGroup, { props: { children: rows } });

		expect(screen.getByText("First").parentElement?.parentElement).toHaveClass(
			"px-3",
		);
	});
});
