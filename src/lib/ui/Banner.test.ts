import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Banner from "./Banner.svelte";

const children = createRawSnippet(() => ({
	render: () => "<span>Merging</span>",
}));
const icon = createRawSnippet(() => ({
	render: () => "<i data-testid='icon'></i>",
}));

describe(Banner, () => {
	it.each([
		["warning", "bg-banner-warning-bg", "text-banner-warning-border"],
		["info", "bg-banner-info-bg", "text-banner-info-border"],
		["neutral", "bg-muted-bg", "text-text-muted"],
	] as const)(
		"tints itself and its icon in the %s color",
		(tone, fill, drawn) => {
			render(Banner, { props: { tone, icon, children } });

			expect(screen.getByText("Merging").parentElement).toHaveClass(fill);
			expect(screen.getByTestId("icon").parentElement).toHaveClass(drawn);
		},
	);

	it("holds only what it says where it has no icon", () => {
		render(Banner, { props: { tone: "info", children } });

		expect(screen.getByText("Merging").parentElement?.children).toHaveLength(1);
	});

	it("passes a role through, so an alert is read out", () => {
		render(Banner, { props: { tone: "warning", role: "alert", children } });

		expect(screen.getByRole("alert")).toHaveTextContent("Merging");
	});
});
