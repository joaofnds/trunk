import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import Keycaps from "./Keycaps.svelte";

describe(Keycaps, () => {
	it("marks each key of the shortcut up as a key of its own", () => {
		const { container } = render(Keycaps, { props: { keys: ["J", "K"] } });

		const caps = Array.from(container.querySelectorAll("kbd"));
		expect(caps.map((cap) => cap.textContent)).toEqual(["J", "K"]);
	});

	it.each([
		{ platform: "MacIntel", shift: "⇧" },
		{ platform: "Win32", shift: "Shift" },
	])("names Shift $shift on $platform", ({ platform, shift }) => {
		runOnPlatform(platform);

		render(Keycaps, { props: { keys: ["⇧", "↑"] } });

		expect(screen.getByText(shift)).toBeVisible();
	});
});
