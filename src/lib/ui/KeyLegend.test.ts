import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import KeyLegend from "./KeyLegend.svelte";

describe(KeyLegend, () => {
	it("lists what each shortcut does beside its keys", () => {
		render(KeyLegend, {
			props: {
				shortcuts: [
					{ keys: ["J", "K"], action: "Move" },
					{ keys: ["R"], action: "Reply" },
				],
			},
		});

		const legend = screen.getByRole("list", { name: "Keyboard shortcuts" });
		const entries = Array.from(legend.children, (entry) =>
			entry.textContent?.replace(/\s+/g, ""),
		);
		expect(entries).toEqual(["JKMove", "RReply"]);
	});

	it("lists two keys that do the same", () => {
		render(KeyLegend, {
			props: {
				shortcuts: [
					{ keys: ["↵"], action: "Up" },
					{ keys: ["⌫"], action: "Up" },
				],
			},
		});

		expect(screen.getAllByText("Up")).toHaveLength(2);
	});
});
