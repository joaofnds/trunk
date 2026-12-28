import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

let app: StartupHarness;

beforeEach(async () => {
	app = StartupHarness.withThreeTabs();
	await app.launch();
});

describe(App, () => {
	describe("a failure one repository reported", () => {
		beforeEach(async () => {
			app.host.refuses("list_stashes", {
				code: "io_error",
				message: "The stash list is unreadable.",
			});
			await fireEvent.click(screen.getByRole("button", { name: "Pop" }));
			await repliesShown();
		});

		it("does not name the repository on screen", () => {
			expect(
				screen.getByRole("button", { name: "The stash list is unreadable." }),
			).toBeVisible();
		});

		it("names its repository while another one is on screen", async () => {
			await app.activate("last");

			expect(
				screen.getByRole("button", {
					name: "active The stash list is unreadable.",
				}),
			).toBeVisible();
		});
	});
});
