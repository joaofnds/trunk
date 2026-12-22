import { describe, expect, it, vi } from "vitest";
import { nativeMenus } from "../__tests__/helpers/native-menu-fake.js";
import { popupMenu } from "./native-menu.js";
import { toasts } from "./toast.svelte.js";

vi.mock(
	"@tauri-apps/api/menu",
	() => import("../__tests__/helpers/native-menu-fake.js"),
);

const HOSTILE = "Push \u202eniam\u202c to origin\u2028Delete main";
const SHOWN = "Push \ufffdniam\ufffd to origin\ufffdDelete main";
const NOTHING = () => {};

function shown(): string[] {
	return toasts.items.map((toast) => toast.message);
}

describe("popupMenu", () => {
	it("divides the groups that hold an entry", async () => {
		await popupMenu([
			[],
			[{ text: "Stage", action: NOTHING }],
			[],
			[
				{ text: "Copy path", action: NOTHING },
				{ text: "Discard", action: NOTHING },
			],
			[],
		]);

		expect(nativeMenus.groups()).toEqual([["Stage"], ["Copy path", "Discard"]]);
	});

	it("frees the menu once it closes", async () => {
		await popupMenu([[{ text: "Stage", action: NOTHING }]]);

		expect(nativeMenus.allFreed).toBe(true);
	});

	it("shows labels with the characters that would change their layout replaced", async () => {
		await popupMenu([
			[
				{ text: HOSTILE, action: NOTHING },
				{ text: HOSTILE, checked: true, action: NOTHING },
				{ text: HOSTILE, groups: [[{ text: HOSTILE, action: NOTHING }]] },
			],
		]);

		expect(nativeMenus.entries()).toEqual([
			{ text: SHOWN, enabled: true },
			{ text: SHOWN, enabled: true, checked: true },
			{
				text: SHOWN,
				enabled: true,
				entries: [{ text: SHOWN, enabled: true }],
			},
		]);
	});

	it("keeps a long label whole, since cutting it could drop the remote it names", async () => {
		const label = `Delete ${"t".repeat(80)} from upstream`;

		await popupMenu([[{ text: label, action: NOTHING }]]);

		expect(nativeMenus.labels()).toEqual([label]);
	});

	it("shows an entry that is off as off", async () => {
		await popupMenu([[{ text: "Pull", enabled: false, action: NOTHING }]]);

		expect(nativeMenus.entry("Pull").enabled).toBe(false);
	});

	it("runs the action of the entry chosen in a fold", async () => {
		const ran: string[] = [];
		await popupMenu([
			[
				{
					text: "Reset...",
					groups: [
						[
							{ text: "Soft", action: () => ran.push("soft") },
							{ text: "Hard", action: () => ran.push("hard") },
						],
					],
				},
			],
		]);

		await nativeMenus.choose("Hard");

		expect(ran).toEqual(["hard"]);
	});

	describe("when an entry's action fails", () => {
		async function chosen(text: string, action: () => unknown) {
			await popupMenu([[{ text, action }]]);
			await nativeMenus.choose(text);
		}

		it("shows the error of an action that rejects", async () => {
			await chosen("Checkout Commit...", () =>
				Promise.reject(new Error("No dialog could open")),
			);

			expect(shown().at(-1)).toBe("No dialog could open");
		});

		it("shows the error of an action that throws", async () => {
			await chosen("Author", () => {
				throw new Error("Nothing to show");
			});

			expect(shown().at(-1)).toBe("Nothing to show");
		});

		it("names the entry when the failure says nothing", async () => {
			await chosen("Checkout Commit...", () => Promise.reject(undefined));

			expect(shown().at(-1)).toBe("Checkout Commit failed");
		});
	});
});
