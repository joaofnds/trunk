import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { closeOf, tabNamed } from "../../__tests__/helpers/tab-strip-parts.js";
import {
	aTab,
	auxClick,
	ShownTabStrip,
} from "../../__tests__/helpers/tabs/shown-tab-strip.js";
import TabBar from "./TabBar.svelte";

describe(TabBar, () => {
	let strip: ShownTabStrip;

	beforeEach(async () => {
		strip = await ShownTabStrip.show({
			tabs: [aTab("trunk"), aTab("other")],
		});
	});

	it("opens a tab on a press of the primary button", async () => {
		await fireEvent.mouseDown(tabNamed("other"), { button: 0 });

		expect(strip.activated).toEqual(["other"]);
	});

	it.each([1, 2])("opens no tab on a press of button %i", async (button) => {
		await fireEvent.mouseDown(tabNamed("other"), { button });

		expect(strip.activated).toEqual([]);
	});

	describe.each([
		{ target: "a tab", find: tabNamed },
		{ target: "a tab's close", find: closeOf },
	])("on $target", ({ find }) => {
		it("opens the tab's menu in place of the webview's on a right click", async () => {
			const webviewMenu = await fireEvent.contextMenu(find("other"));

			expect(strip.menus).toEqual(["other"]);
			expect(webviewMenu).toBe(false);
		});

		it("closes the tab in place of the webview's action on a middle click", async () => {
			const webviewAction = await auxClick(find("other"), 1);

			expect(strip.closed).toEqual([{ id: "other", forced: false }]);
			expect(webviewAction).toBe(false);
		});

		it("keeps the tab open on an auxiliary click of the right button", async () => {
			await auxClick(find("other"), 2);

			expect(strip.closed).toEqual([]);
		});
	});

	describe("on a tab's close", () => {
		it("closes a background tab without opening it", async () => {
			await fireEvent.mouseDown(closeOf("other"), { button: 0 });
			await fireEvent.click(closeOf("other"));

			expect(strip.closed).toEqual([{ id: "other", forced: false }]);
			expect(strip.activated).toEqual([]);
		});

		it("forces the close while Shift is held", async () => {
			await fireEvent.click(closeOf("other"), { shiftKey: true });

			expect(strip.closed).toEqual([{ id: "other", forced: true }]);
		});

		it.each([0, 1, 2])(
			"leaves the focus where it is on a press of button %i",
			async (button) => {
				tabNamed("trunk").focus();

				const webviewFocus = await fireEvent.mouseDown(closeOf("other"), {
					button,
				});

				expect(webviewFocus).toBe(false);
				expect(tabNamed("trunk")).toHaveFocus();
			},
		);
	});
});
