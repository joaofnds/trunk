import { CheckMenuItem, MenuItem, Submenu } from "@tauri-apps/api/menu";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { nativeMenu } from "./native-menu.js";
import { _resetToasts, toasts } from "./toast.svelte.js";

vi.mock("@tauri-apps/api/menu", () => ({
	Menu: { new: vi.fn().mockResolvedValue({}) },
	MenuItem: { new: vi.fn().mockResolvedValue({}) },
	CheckMenuItem: { new: vi.fn().mockResolvedValue({}) },
	Submenu: { new: vi.fn().mockResolvedValue({}) },
	PredefinedMenuItem: { new: vi.fn().mockResolvedValue({}) },
}));

const HOSTILE = "Push ‮niam‬ to origin Delete main";
const SHOWN = "Push �niam� to origin�Delete main";

function textGiven(made: { mock: { calls: unknown[][] } }): unknown {
	return (made.mock.calls[0]?.[0] as { text?: unknown } | undefined)?.text;
}

/** Runs the action of the item last given to `made`, as choosing it does. */
async function choose(
	made: { mock: { calls: unknown[][] } },
	id = "item",
): Promise<void> {
	const options = made.mock.calls.at(-1)?.[0] as {
		action: (id: string) => unknown;
	};
	await options.action(id);
}

function shown(): string[] {
	return toasts.items.map((toast) => toast.message);
}

beforeEach(() => {
	_resetToasts();
	vi.mocked(MenuItem.new).mockClear();
	vi.mocked(CheckMenuItem.new).mockClear();
	vi.mocked(Submenu.new).mockClear();
});

describe("nativeMenu", () => {
	it("shows an item's label with the characters that would change its layout replaced", async () => {
		const menu = await nativeMenu();

		await menu.MenuItem.new({ text: HOSTILE });

		expect(textGiven(vi.mocked(MenuItem.new))).toBe(SHOWN);
	});

	it("shows a submenu's label with the characters that would change its layout replaced", async () => {
		const menu = await nativeMenu();

		await menu.Submenu.new({ text: HOSTILE, items: [] });

		expect(textGiven(vi.mocked(Submenu.new))).toBe(SHOWN);
	});

	it("shows a check item's label with the characters that would change its layout replaced", async () => {
		const menu = await nativeMenu();

		await menu.CheckMenuItem.new({ text: HOSTILE, checked: true });

		expect(textGiven(vi.mocked(CheckMenuItem.new))).toBe(SHOWN);
	});

	it("keeps a long label whole, since cutting it could drop the remote it names", async () => {
		const menu = await nativeMenu();
		const label = `Delete ${"t".repeat(80)} from upstream`;

		await menu.MenuItem.new({ text: label });

		expect(textGiven(vi.mocked(MenuItem.new))).toBe(label);
	});

	it("keeps the item's state and runs its action", async () => {
		const menu = await nativeMenu();
		const ran: string[] = [];

		await menu.MenuItem.new({
			text: "Pull",
			enabled: false,
			action: (id) => {
				ran.push(id);
			},
		});
		await choose(vi.mocked(MenuItem.new), "pull");

		expect(vi.mocked(MenuItem.new).mock.calls[0][0]).toMatchObject({
			enabled: false,
		});
		expect(ran).toEqual(["pull"]);
	});

	describe("when an item's action fails", () => {
		it("shows the error of an action that rejects", async () => {
			const menu = await nativeMenu();

			await menu.MenuItem.new({
				text: "Checkout Commit...",
				action: () => Promise.reject(new Error("No dialog could open")),
			});
			await choose(vi.mocked(MenuItem.new));

			expect(shown()).toEqual(["No dialog could open"]);
		});

		it("shows the error of a check item's action that throws", async () => {
			const menu = await nativeMenu();

			await menu.CheckMenuItem.new({
				text: "Author",
				action: () => {
					throw new Error("Nothing to show");
				},
			});
			await choose(vi.mocked(CheckMenuItem.new));

			expect(shown()).toEqual(["Nothing to show"]);
		});

		it("names the item when the failure says nothing", async () => {
			const menu = await nativeMenu();

			await menu.MenuItem.new({
				text: "Checkout Commit...",
				action: () => Promise.reject(undefined),
			});
			await choose(vi.mocked(MenuItem.new));

			expect(shown()).toEqual(["Checkout Commit failed"]);
		});
	});
});
