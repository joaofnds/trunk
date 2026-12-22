import { beforeEach, describe, expect, it, vi } from "vitest";
import { aLineAuthor } from "../__tests__/helpers/fake-line-authors.js";
import { showBlameRunMenu } from "./blame-run-menu.js";

vi.mock("@tauri-apps/api/menu", () => {
	const item = () => ({ close: vi.fn() });
	return {
		Menu: { new: vi.fn(async () => ({ popup: vi.fn(), close: vi.fn() })) },
		MenuItem: { new: vi.fn(async () => item()) },
		PredefinedMenuItem: { new: vi.fn(async () => item()) },
		CheckMenuItem: { new: vi.fn(async () => item()) },
		Submenu: { new: vi.fn(async () => item()) },
	};
});

async function offered() {
	const { MenuItem } = await import("@tauri-apps/api/menu");
	return vi.mocked(MenuItem.new).mock.calls.map(([options]) => options);
}

describe("showBlameRunMenu", () => {
	beforeEach(() => vi.clearAllMocks());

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
		for (const options of await offered()) options.action?.(options.text);

		expect((await offered()).map((options) => options.text)).toEqual([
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

		expect((await offered()).map((options) => options.text)).toEqual([
			"Show This Change",
		]);
	});
});
