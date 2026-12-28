import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { srgbOf } from "./contrast/oklch.js";
import { Palette } from "./contrast/palette.js";

const tokens = new Palette(readFileSync("src/tokens.css", "utf8"));
const painted = srgbOf(tokens.color("--color-bg"));

describe("the color a starting window shows", () => {
	it("is the app's own while the window waits for its page", () => {
		const [window] = JSON.parse(
			readFileSync("src-tauri/tauri.conf.json", "utf8"),
		).app.windows;
		const channels = painted.map((channel) =>
			Math.round(channel * 255)
				.toString(16)
				.padStart(2, "0"),
		);

		expect(window.backgroundColor).toBe(`#${channels.join("")}`);
	});

	it("is the app's own while the page waits for its stylesheet", () => {
		const page = readFileSync("index.html", "utf8");
		const background = /background-color: ([^;]+);/.exec(page)?.[1] ?? "";

		expect(srgbOf(tokens.color(background))).toEqual(painted);
	});
});
