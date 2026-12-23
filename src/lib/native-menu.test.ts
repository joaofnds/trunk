import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { type MenuEntry, popupMenu } from "./native-menu.js";
import { toasts } from "./toast.svelte.js";

const HOSTILE = "Push \u202eniam\u202c to origin\u2028Delete main";
const SHOWN = "Push \ufffdniam\ufffd to origin\ufffdDelete main";
const NOTHING = () => {};

function shown(): string[] {
	return toasts.items.map((toast) => toast.message);
}

describe("popupMenu", () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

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

		expect(host.contextMenu.groups()).toEqual([
			["Stage"],
			["Copy path", "Discard"],
		]);
	});

	it("frees the menu once it closes", async () => {
		await popupMenu([[{ text: "Stage", action: NOTHING }]]);

		expect(host.contextMenu.allFreed).toBe(true);
	});

	it.each<[string, MenuEntry]>([
		["an entry", { text: HOSTILE, action: NOTHING }],
		["a marked entry", { text: HOSTILE, checked: true, action: NOTHING }],
		["a fold", { text: HOSTILE, groups: [] }],
	])(
		"replaces the characters that would change the layout of %s",
		async (_what, entry) => {
			await popupMenu([[entry]]);

			expect(host.contextMenu.groups()).toEqual([[SHOWN]]);
		},
	);

	it("replaces the characters that would change the layout of an entry in a fold", async () => {
		await popupMenu([
			[{ text: "Reset...", groups: [[{ text: HOSTILE, action: NOTHING }]] }],
		]);

		expect(host.contextMenu.within("Reset...")).toEqual([SHOWN]);
	});

	it("keeps a long label whole, since cutting it could drop the remote it names", async () => {
		const label = `Delete ${"t".repeat(80)} from upstream`;

		await popupMenu([[{ text: label, action: NOTHING }]]);

		expect(host.contextMenu.groups()).toEqual([[label]]);
	});

	it("shows an entry that is off as off", async () => {
		await popupMenu([[{ text: "Pull", enabled: false, action: NOTHING }]]);

		expect(host.contextMenu.items()).toEqual([
			{ label: "Pull", enabled: false },
		]);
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

		host.contextMenu.choose("Hard");

		expect(ran).toEqual(["hard"]);
	});

	describe("when an entry's action fails", () => {
		async function chosen(text: string, action: () => unknown) {
			await popupMenu([[{ text, action }]]);
			host.contextMenu.choose(text);
			await repliesShown();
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
