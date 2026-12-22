import { describe, expect, it, vi } from "vitest";
import { aLineAuthor } from "../__tests__/helpers/fake-line-authors.js";
import { nativeMenus } from "../__tests__/helpers/native-menu-fake.js";
import { showBlameRunMenu } from "./blame-run-menu.js";

vi.mock(
	"@tauri-apps/api/menu",
	() => import("../__tests__/helpers/native-menu-fake.js"),
);

describe("showBlameRunMenu", () => {
	it("offers the change and the file before it", async () => {
		const change = aLineAuthor("Ana Lima", {
			commit: "fade",
			path: "src/backoff.ts",
		});
		const opened: unknown[] = [];

		await showBlameRunMenu({
			change,
			onopen: (author) => opened.push(["open", author]),
			onbefore: (author) => opened.push(["before", author]),
		});
		for (const label of nativeMenus.labels()) nativeMenus.press(label);

		expect(nativeMenus.labels()).toEqual([
			"Show This Change",
			"Show File Before This Change",
		]);
		expect(opened).toEqual([
			["open", change],
			["before", change],
		]);
	});

	it("offers no file before a change that had no parent", async () => {
		await showBlameRunMenu({
			change: aLineAuthor("Ana Lima", null),
			onopen: () => {},
			onbefore: () => {},
		});

		expect(nativeMenus.labels()).toEqual(["Show This Change"]);
	});
});
