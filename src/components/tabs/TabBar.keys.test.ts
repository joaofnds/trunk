import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { describe, expect, it } from "vitest";
import {
	chipOf,
	itemOf,
	tabNamed,
} from "../../__tests__/helpers/tab-strip-parts.js";
import {
	aTab,
	ShownTabStrip,
} from "../../__tests__/helpers/tabs/shown-tab-strip.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import TabBar from "./TabBar.svelte";

const trunk = aTab("trunk");
const other = aTab("other");
const third = aTab("third");

describe(TabBar, () => {
	describe("on a focused tab", () => {
		it.each(["Enter", " "])("opens it on %j", async (key) => {
			const strip = await ShownTabStrip.show({ tabs: [trunk, other] });

			await fireEvent.keyDown(tabNamed("other"), { key });

			expect(strip.activated).toEqual(["other"]);
		});

		it.each(["a", "Tab", "Escape", "ArrowRight"])(
			"opens nothing on %j",
			async (key) => {
				const strip = await ShownTabStrip.show({ tabs: [trunk, other] });

				await fireEvent.keyDown(tabNamed("other"), { key });

				expect(strip.activated).toEqual([]);
			},
		);

		it.each([
			{ key: "ArrowRight", from: "trunk", to: "other" },
			{ key: "ArrowLeft", from: "other", to: "trunk" },
			{ key: "Home", from: "other", to: "trunk" },
			{ key: "End", from: "trunk", to: "other" },
		])("opens $to on $key from $from", async ({ key, from, to }) => {
			const strip = await ShownTabStrip.show({ tabs: [trunk, other] });

			await fireEvent.keyDown(tabNamed(from), { key });

			expect(strip.activated).toEqual([to]);
		});
	});

	describe("the strip's one Tab stop", () => {
		const work: TabGroup = {
			id: "work",
			name: "Work",
			color: 1,
			folded: false,
			members: ["other"],
		};

		function showGroups() {
			return ShownTabStrip.show({
				tabs: [trunk, other],
				groups: [work],
				closed: [
					{
						id: "old",
						name: "Old",
						color: 2,
						after: "other",
						tabs: [aTab("kept")],
					},
				],
			});
		}

		function stopsIn({ list }: ShownTabStrip): HTMLElement[] {
			return Array.from(list.querySelectorAll("button")).filter(
				({ tabIndex }) => tabIndex === 0,
			);
		}

		it("is the selected tab, with New tab a stop of its own", async () => {
			const strip = await showGroups();

			expect(stopsIn(strip)).toEqual([tabNamed("trunk")]);
			expect(screen.getByRole("button", { name: "New tab" }).tabIndex).toBe(0);
		});

		it("follows the focus over the groups' chips", async () => {
			const strip = await showGroups();
			tabNamed("trunk").focus();
			await fireEvent.keyDown(tabNamed("trunk"), { key: "ArrowRight" });
			const afterArrow = stopsIn(strip);

			await fireEvent.keyDown(chipOf("Work"), { key: "End" });

			expect(afterArrow).toEqual([chipOf("Work")]);
			expect(stopsIn(strip)).toEqual([chipOf("Old")]);
			expect(chipOf("Old")).toHaveFocus();
		});

		it("goes back to the selected tab once the focus leaves the strip", async () => {
			const strip = await showGroups();
			chipOf("Work").focus();

			screen.getByRole("button", { name: "New tab" }).focus();
			await tick();

			expect(stopsIn(strip)).toEqual([tabNamed("trunk")]);
		});

		it("goes back to the selected tab, focus and all, when its group disappears", async () => {
			const strip = await showGroups();
			chipOf("Work").focus();

			await strip.given({ groups: [], closed: [], tabs: [trunk] });

			expect(stopsIn(strip)).toEqual([tabNamed("trunk")]);
			expect(tabNamed("trunk")).toHaveFocus();
		});
	});

	describe("the focus", () => {
		it("goes to the selected tab when the focused tab closes", async () => {
			const strip = await ShownTabStrip.show({ tabs: [trunk, other] });
			tabNamed("trunk").focus();

			await strip.given({ tabs: [other], activeTabId: "other" });

			expect(tabNamed("other")).toHaveFocus();
		});

		it("follows the selection when a shortcut switches tabs", async () => {
			const strip = await ShownTabStrip.show({ tabs: [trunk, other] });
			tabNamed("trunk").focus();

			await strip.given({ activeTabId: "other" });

			expect(tabNamed("other")).toHaveFocus();
		});

		it.each([
			{ way: "left", tabs: [other, trunk, third] },
			{ way: "right", tabs: [trunk, third, other] },
		])("stays on a tab the strip moves $way", async ({ tabs }) => {
			const strip = await ShownTabStrip.show({ tabs: [trunk, other, third] });
			tabNamed("other").focus();

			await strip.given({ tabs });

			expect(tabNamed("other")).toHaveFocus();
		});
	});

	describe("moving a tab", () => {
		function showThree() {
			return ShownTabStrip.show({ tabs: [trunk, other, third] });
		}

		it.each([
			{ modifier: "Cmd", keys: { metaKey: true } },
			{ modifier: "Ctrl", keys: { ctrlKey: true } },
		])(
			"goes one place left on $modifier+Shift+Left without opening it",
			async ({ keys }) => {
				const strip = await showThree();

				const webviewAction = await fireEvent.keyDown(tabNamed("other"), {
					key: "ArrowLeft",
					shiftKey: true,
					...keys,
				});

				expect(strip.arrangedOrders).toEqual([["other", "trunk", "third"]]);
				expect(strip.activated).toEqual([]);
				expect(webviewAction).toBe(false);
			},
		);

		it.each([
			{ modifier: "Cmd", keys: { metaKey: true } },
			{ modifier: "Ctrl", keys: { ctrlKey: true } },
		])(
			"goes one place right on $modifier+Shift+Right without opening it",
			async ({ keys }) => {
				const strip = await showThree();

				const webviewAction = await fireEvent.keyDown(tabNamed("other"), {
					key: "ArrowRight",
					shiftKey: true,
					...keys,
				});

				expect(strip.arrangedOrders).toEqual([["trunk", "third", "other"]]);
				expect(strip.activated).toEqual([]);
				expect(webviewAction).toBe(false);
			},
		);

		it.each([
			{ name: "trunk", key: "ArrowLeft" },
			{ name: "third", key: "ArrowRight" },
		])(
			"leaves $name at its end of the strip on $key",
			async ({ name, key }) => {
				const strip = await showThree();

				await fireEvent.keyDown(tabNamed(name), {
					key,
					metaKey: true,
					shiftKey: true,
				});

				expect(strip.arrangedOrders).toEqual([]);
			},
		);

		it("brings the moved tab into view", async () => {
			const strip = await showThree();
			tabNamed("other").focus();

			const revealed = await strip.revealedBy(async () => {
				await fireEvent.keyDown(tabNamed("other"), {
					key: "ArrowRight",
					metaKey: true,
					shiftKey: true,
				});
				await strip.given({ tabs: strip.arranged[0].tabs });
			});

			expect(revealed).toContain(itemOf("other"));
		});
	});

	describe("moving a group", () => {
		const pair: TabGroup = {
			id: "pair",
			name: "Pair",
			color: 1,
			folded: false,
			members: ["other", "third"],
		};
		const tabs = [trunk, other, third, aTab("fourth")];

		const left = ["other", "third", "trunk", "fourth"];
		const right = ["trunk", "fourth", "other", "third"];

		it.each([
			{ chord: "Cmd+Shift+Left", key: "ArrowLeft", metaKey: true, to: left },
			{ chord: "Ctrl+Shift+Left", key: "ArrowLeft", ctrlKey: true, to: left },
			{ chord: "Cmd+Shift+Right", key: "ArrowRight", metaKey: true, to: right },
			{
				chord: "Ctrl+Shift+Right",
				key: "ArrowRight",
				ctrlKey: true,
				to: right,
			},
		])(
			"takes the group and its tabs one place over on $chord from its chip",
			async ({ to, chord: _chord, ...keys }) => {
				const strip = await ShownTabStrip.show({ tabs, groups: [pair] });

				const webviewAction = await fireEvent.keyDown(chipOf("Pair"), {
					shiftKey: true,
					...keys,
				});

				expect(strip.arrangedOrders).toEqual([to]);
				expect(strip.arranged[0].groups).toEqual([pair]);
				expect(strip.folded).toEqual([]);
				expect(webviewAction).toBe(false);
			},
		);

		it("moves a folded group without opening it", async () => {
			const strip = await ShownTabStrip.show({
				tabs,
				groups: [{ ...pair, folded: true }],
			});

			await fireEvent.keyDown(chipOf("Pair"), {
				key: "ArrowRight",
				metaKey: true,
				shiftKey: true,
			});

			expect(strip.arrangedOrders).toEqual([right]);
			expect(strip.arranged[0].groups).toEqual([{ ...pair, folded: true }]);
		});

		it("leaves the group at its end of the strip", async () => {
			const strip = await ShownTabStrip.show({
				tabs,
				groups: [{ ...pair, members: ["trunk", "other"] }],
			});

			await fireEvent.keyDown(chipOf("Pair"), {
				key: "ArrowLeft",
				metaKey: true,
				shiftKey: true,
			});

			expect(strip.arrangedOrders).toEqual([]);
		});

		it("brings the chip into view and keeps the focus on it", async () => {
			const strip = await ShownTabStrip.show({ tabs, groups: [pair] });
			chipOf("Pair").focus();

			const revealed = await strip.revealedBy(async () => {
				await fireEvent.keyDown(chipOf("Pair"), {
					key: "ArrowRight",
					metaKey: true,
					shiftKey: true,
				});
				await strip.given({ tabs: strip.arranged[0].tabs });
			});

			expect(revealed.at(-1)).toBe(chipOf("Pair"));
			expect(chipOf("Pair")).toHaveFocus();
		});
	});
});
