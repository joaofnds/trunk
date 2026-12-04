import { fireEvent, screen, within } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";

/** The Settings dialog, once the application shows it. */
async function settings(): Promise<HTMLElement> {
	return screen.findByRole("dialog", { name: "Settings" });
}

describe("the sharing setting", () => {
	afterEach(teardown);

	it.runIf(process.platform === "darwin")(
		"holds Turn On on a Mac more than one person signs in to, and names them",
		async () => {
			const app = await setup({ accounts: ["ada", "eve"] });
			await app.settled();

			await fireEvent.keyDown(window, { key: ",", metaKey: true });
			const dialog = await settings();

			const reasons = await within(dialog).findByRole("list", {
				name: "Why this Mac cannot share",
			});
			expect(within(reasons).getByText(/more than one account/)).toBeTruthy();
			expect(within(dialog).getByText("ada, eve")).toBeTruthy();
			expect(
				within(dialog)
					.getByRole("button", { name: "Turn On" })
					.hasAttribute("disabled"),
			).toBe(true);
			expect(app.invokes().map(({ cmd }) => cmd)).not.toContain(
				"sharing_turn_on",
			);
		},
	);

	it.runIf(process.platform !== "darwin")(
		"says off macOS that sharing is available there, and offers nothing",
		async () => {
			const app = await setup({ accounts: ["ada", "eve"] });
			await app.settled();

			await fireEvent.keyDown(window, { key: ",", metaKey: true });
			const dialog = await settings();

			expect(
				await within(dialog).findByText("Sharing is available on macOS"),
			).toBeTruthy();
			expect(within(dialog).queryByRole("button", { name: "Turn On" })).toBe(
				null,
			);
		},
	);

	it("opens from the Settings menu item", async () => {
		const app = await setup({ accounts: ["ada"] });
		await app.settled();

		await app.events.settingsChosen();

		expect(
			within(await settings()).getByRole("heading", { name: "Sharing" }),
		).toBeTruthy();
	});
});
