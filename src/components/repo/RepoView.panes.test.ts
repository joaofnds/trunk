import { screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
	type Pane,
	paneDivider,
} from "../../__tests__/helpers/pane-divider.js";
import {
	RepoPanes,
	windowAt,
} from "../../__tests__/helpers/repo/repo-panes.js";
import { RepoViewHost } from "../../__tests__/helpers/repo-view-host.js";
import RepoView from "./RepoView.svelte";

const COLLAPSED = {
	sidebar: { collapsed: true },
	detailPane: { collapsed: true },
};

beforeEach(() => {
	RepoViewHost.untilTestEnds();
	windowAt(2000);
});

describe(RepoView, () => {
	describe("side panes", () => {
		it("tell assistive tech their width and the widths they move between", async () => {
			const panes = await RepoPanes.open();

			expect(panes.widths).toEqual({ sidebar: 200, "detail pane": 300 });
			expect(paneDivider("sidebar")).toHaveAttribute("aria-valuemax", "600");
			expect(paneDivider("detail pane")).toHaveAttribute(
				"aria-valuemax",
				"700",
			);
		});

		it("take no room while collapsed", async () => {
			const panes = await RepoPanes.open(COLLAPSED);

			expect(panes.widths).toEqual({ sidebar: 0, "detail pane": 0 });
		});

		describe("moved with a key", () => {
			it.each<{ pane: Pane; moved: string }>([
				{ pane: "sidebar", moved: "sidebar width 208" },
				{ pane: "detail pane", moved: "detail pane width 292" },
			])(
				"follow ArrowRight on the divider of the $pane",
				async ({ pane, moved }) => {
					const panes = await RepoPanes.open();

					await panes.press(pane, "ArrowRight");

					expect(panes.changes).toEqual([moved]);
				},
			);

			it.each<{ pane: Pane; key: string; widest: string }>([
				{ pane: "sidebar", key: "ArrowRight", widest: "sidebar width 600" },
				{
					pane: "detail pane",
					key: "ArrowLeft",
					widest: "detail pane width 700",
				},
			])(
				"stop at the widest a drag makes the $pane",
				async ({ pane, key, widest }) => {
					const panes = await RepoPanes.open({
						sidebar: { width: 596 },
						detailPane: { width: 696 },
					});

					await panes.press(pane, key);

					expect(panes.changes).toEqual([widest]);
				},
			);

			it.each<{ pane: Pane; key: string; collapsed: string }>([
				{
					pane: "sidebar",
					key: "ArrowLeft",
					collapsed: "sidebar collapsed true",
				},
				{
					pane: "detail pane",
					key: "ArrowRight",
					collapsed: "detail pane collapsed true",
				},
			])(
				"collapse the $pane under its floor and keep the focus on its divider",
				async ({ pane, key, collapsed }) => {
					const panes = await RepoPanes.open({
						sidebar: { width: 116 },
						detailPane: { width: 204 },
					});
					paneDivider(pane).focus();

					await panes.press(pane, key);

					expect(panes.changes).toEqual([collapsed]);
					expect(paneDivider(pane)).toHaveFocus();
				},
			);

			it.each<{ pane: Pane; key: string; kept: string }>([
				{ pane: "sidebar", key: "ArrowLeft", kept: "sidebar width 126" },
				{
					pane: "detail pane",
					key: "ArrowRight",
					kept: "detail pane width 214",
				},
			])(
				"keep the width the $pane had before the steps that closed it",
				async ({ pane, key, kept }) => {
					const panes = await RepoPanes.open({
						sidebar: { width: 126 },
						detailPane: { width: 214 },
					});

					await panes.press(pane, key);
					await panes.press(pane, key);

					expect(panes.changes.at(-1)).toBe(kept);
				},
			);

			it.each<{ pane: Pane; key: string; reopened: readonly string[] }>([
				{
					pane: "sidebar",
					key: "ArrowRight",
					reopened: ["sidebar collapsed false", "sidebar width 112"],
				},
				{
					pane: "detail pane",
					key: "ArrowLeft",
					reopened: ["detail pane collapsed false", "detail pane width 200"],
				},
			])(
				"reopen the $pane at its floor with a widening step",
				async ({ pane, key, reopened }) => {
					const panes = await RepoPanes.open(COLLAPSED);

					await panes.press(pane, key);

					expect(panes.changes).toEqual(reopened);
				},
			);

			it.each<{ pane: Pane; key: string }>([
				{ pane: "sidebar", key: "ArrowLeft" },
				{ pane: "detail pane", key: "ArrowRight" },
			])(
				"leave the $pane collapsed on a step that would narrow it",
				async ({ pane, key }) => {
					const panes = await RepoPanes.open(COLLAPSED);

					await panes.press(pane, key);

					expect(panes.changes).toEqual([]);
				},
			);
		});

		describe("on Enter on their divider", () => {
			it.each<{ pane: Pane; collapsed: string }>([
				{ pane: "sidebar", collapsed: "sidebar collapsed true" },
				{ pane: "detail pane", collapsed: "detail pane collapsed true" },
			])(
				"collapse the open $pane and keep the focus on its divider",
				async ({ pane, collapsed }) => {
					const panes = await RepoPanes.open();
					paneDivider(pane).focus();

					await panes.press(pane, "Enter");

					expect(panes.changes).toEqual([collapsed]);
					expect(panes.widths[pane]).toBe(0);
					expect(paneDivider(pane)).toHaveFocus();
				},
			);

			it.each<{ pane: Pane; reopened: string }>([
				{ pane: "sidebar", reopened: "sidebar collapsed false" },
				{ pane: "detail pane", reopened: "detail pane collapsed false" },
			])("reopen the $pane at the width it had", async ({ pane, reopened }) => {
				const panes = await RepoPanes.open(COLLAPSED);

				await panes.press(pane, "Enter");

				expect(panes.changes).toEqual([reopened]);
			});
		});

		describe("dragged", () => {
			it.each<{ pane: Pane; to: number; widest: string }>([
				{ pane: "sidebar", to: 1500, widest: "sidebar width 600" },
				{ pane: "detail pane", to: 500, widest: "detail pane width 700" },
			])("stop the $pane at its widest", async ({ pane, to, widest }) => {
				const panes = await RepoPanes.open();

				await panes.drag(pane, 1000, to);

				expect(panes.changes).toEqual([widest]);
			});

			it.each<{ pane: Pane; to: number; collapsed: readonly string[] }>([
				{
					pane: "sidebar",
					to: 879,
					collapsed: ["sidebar collapsed true", "sidebar width 200"],
				},
				{
					pane: "detail pane",
					to: 1101,
					collapsed: ["detail pane collapsed true", "detail pane width 300"],
				},
			])(
				"collapse the $pane under its floor",
				async ({ pane, to, collapsed }) => {
					const panes = await RepoPanes.open();

					await panes.drag(pane, 1000, to);

					expect(panes.changes).toEqual(collapsed);
				},
			);

			it.each<{ pane: Pane; through: readonly number[]; kept: string }>([
				{ pane: "sidebar", through: [882, 800], kept: "sidebar width 200" },
				{
					pane: "detail pane",
					through: [1098, 1300],
					kept: "detail pane width 300",
				},
			])(
				"keep the width the $pane had before the drag that closed it",
				async ({ pane, through, kept }) => {
					const panes = await RepoPanes.open();

					await panes.drag(pane, 1000, ...through);

					expect(panes.changes.at(-1)).toBe(kept);
				},
			);

			it("keep the width through a drag that opens a pane and closes it again", async () => {
				const panes = await RepoPanes.open({
					detailPane: { width: 300, collapsed: true },
				});

				await panes.drag("detail pane", 1000, 900, 1000);

				expect(panes.changes.at(-1)).toBe("detail pane width 300");
			});

			it.each<{ pane: Pane; to: number; reopened: readonly string[] }>([
				{
					pane: "sidebar",
					to: 1112,
					reopened: ["sidebar collapsed false", "sidebar width 112"],
				},
				{
					pane: "detail pane",
					to: 800,
					reopened: ["detail pane collapsed false", "detail pane width 200"],
				},
			])("reopen the $pane at its floor", async ({ pane, to, reopened }) => {
				const panes = await RepoPanes.open(COLLAPSED);

				await panes.drag(pane, 1000, to);

				expect(panes.changes).toEqual(reopened);
			});

			it.each<{ pane: Pane; to: number; width: number }>([
				{ pane: "sidebar", to: 1040, width: 240 },
				{ pane: "detail pane", to: 960, width: 340 },
			])(
				"keep the width of the $pane once released",
				async ({ pane, to, width }) => {
					const panes = await RepoPanes.open();

					await panes.drag(pane, 1000, to);

					expect(panes.keptWidths[pane]).toBe(width);
				},
			);
		});

		describe("collapsing around the focus", () => {
			it("takes it from the detail pane", async () => {
				const panes = await RepoPanes.open({ detailPane: { width: 204 } });
				const [field] = await screen.findAllByRole("textbox", {
					name: "Description",
				});
				field.focus();

				await panes.press("detail pane", "ArrowRight");

				expect(field).not.toHaveFocus();
			});

			it("takes it from the sidebar", async () => {
				const panes = await RepoPanes.open({ sidebar: { width: 116 } });
				const filter = await screen.findByRole("textbox", {
					name: "Filter branches, tags, stashes",
				});
				filter.focus();

				await panes.press("sidebar", "ArrowLeft");

				expect(filter).not.toHaveFocus();
			});
		});

		describe("in a narrower window", () => {
			it.each<{ pane: Pane; to: number; stopped: string }>([
				{ pane: "sidebar", to: 1500, stopped: "sidebar width 572" },
				{ pane: "detail pane", to: 0, stopped: "detail pane width 672" },
			])(
				"stop the $pane where the center would go under its floor",
				async ({ pane, to, stopped }) => {
					windowAt(1280);
					const panes = await RepoPanes.open();

					await panes.drag(pane, 1000, to);

					expect(panes.changes).toEqual([stopped]);
				},
			);

			describe("too narrow for the widths the user set", () => {
				const asSet = { sidebar: { width: 280 }, detailPane: { width: 300 } };

				it("narrow so the center keeps its floor", async () => {
					windowAt(854);

					const panes = await RepoPanes.open(asSet);

					expect(panes.widths).toEqual({ sidebar: 196, "detail pane": 250 });
				});

				it("return to the widths the user set once the window widens", async () => {
					const window = windowAt(854);
					const panes = await RepoPanes.open(asSet);

					window.resize(1280);
					await tick();

					expect(panes.widths).toEqual({ sidebar: 280, "detail pane": 300 });
				});

				it("keep the widths the user set through a press that moves no divider", async () => {
					const window = windowAt(854);
					const panes = await RepoPanes.open(asSet);

					await panes.drag("sidebar", 1000);
					window.resize(1280);
					await tick();

					expect(panes.widths).toEqual({ sidebar: 280, "detail pane": 300 });
				});

				it("keep the detail pane's width through a step the collapsed sidebar cannot take", async () => {
					const window = windowAt(1000);
					const panes = await RepoPanes.open({
						sidebar: { collapsed: true },
						detailPane: { width: 700 },
					});

					await panes.press("sidebar", "ArrowLeft");
					window.resize(1600);
					await tick();

					expect(panes.widths["detail pane"]).toBe(700);
				});

				it("never offer a maximum below their floor", async () => {
					windowAt(500);

					await RepoPanes.open({
						sidebar: { width: 220 },
						detailPane: { width: 280 },
					});

					expect(paneDivider("sidebar")).toHaveAttribute(
						"aria-valuemax",
						"112",
					);
					expect(paneDivider("detail pane")).toHaveAttribute(
						"aria-valuemax",
						"200",
					);
				});

				it("keep the detail pane where it is drawn while the sidebar is dragged", async () => {
					windowAt(854);
					const panes = await RepoPanes.open(asSet);

					await panes.drag("sidebar", 1000, 980);

					expect(panes.widths).toEqual({ sidebar: 176, "detail pane": 250 });
					expect(panes.keptWidths["detail pane"]).toBe(250);
				});
			});
		});

		describe("in review mode", () => {
			it("show the reviews where the branches and stashes were", async () => {
				await RepoPanes.open({ reviewActive: true });

				expect(
					await screen.findByRole("navigation", { name: "Reviews" }),
				).toBeVisible();
				expect(screen.getByTestId("branch-sidebar")).not.toBeVisible();
			});

			it("resize the reviews with the sidebar's divider", async () => {
				const panes = await RepoPanes.open({
					sidebar: { width: 200 },
					reviewActive: true,
				});

				await panes.drag("sidebar", 1000, 1040);

				expect(panes.changes).toEqual(["sidebar width 240"]);
			});

			it("hide the reviews while the sidebar is collapsed", async () => {
				await RepoPanes.open({
					sidebar: { collapsed: true },
					reviewActive: true,
				});
				await vi.dynamicImportSettled();
				await tick();

				expect(
					screen.queryByRole("navigation", { name: "Reviews" }),
				).toBeNull();
			});

			it("leave no room for details", async () => {
				await RepoPanes.open({ reviewActive: true });
				await screen.findByRole("navigation", { name: "Reviews" });

				expect(
					screen.queryByRole("slider", { name: "Resize detail pane" }),
				).toBeNull();
			});
		});
	});
});
