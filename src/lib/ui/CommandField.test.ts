import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import CommandField from "./CommandField.svelte";

describe("CommandField", () => {
	it("shows the command in the mono face", () => {
		render(CommandField, {
			props: { command: "tailscale status", oncopy: () => undefined },
		});

		expect(screen.getByText("tailscale status")).toHaveClass("font-mono");
	});

	it("asks for the command to be copied when its button is pressed", async () => {
		const copied: string[] = [];
		render(CommandField, {
			props: {
				command: "tailscale status",
				oncopy: (command) => copied.push(command),
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Copy command" }));

		expect(copied).toEqual(["tailscale status"]);
	});
});
