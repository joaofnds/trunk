import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { RestoredApp } from "./__tests__/helpers/app/restored-app.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import { runOnPlatform } from "./__tests__/helpers/run-on-platform.js";
import App from "./App.svelte";

describe(App, () => {
	describe("title bar", () => {
		it.each([
			{ platform: "MacIntel", room: "78px" },
			{ platform: "Win32", room: "0px" },
			{ platform: "Linux x86_64", room: "0px" },
		])(
			"leaves $room for window buttons on $platform",
			async ({ platform, room }) => {
				runOnPlatform(platform);

				RestoredApp.withOneTab().start();
				await repliesShown();

				expect(screen.getByRole("banner")).toHaveStyle({ paddingLeft: room });
			},
		);
	});
});
