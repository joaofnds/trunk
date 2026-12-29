import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	pressCommandWith,
	REPO_A,
	RestoredApp,
} from "./__tests__/helpers/app/restored-app.js";
import { reviewsList } from "./__tests__/helpers/app/reviews-list.js";
import { paneDivider, paneWidth } from "./__tests__/helpers/pane-divider.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import { openReview } from "./__tests__/helpers/stored-reviews.js";
import App from "./App.svelte";
import {
	DEFAULT_DETAIL_PANE_WIDTH,
	DEFAULT_SIDEBAR_WIDTH,
} from "./lib/repo/pane-preferences.js";

const NOT_SAVED = "Could not save the side pane layout: could not write";
const NOT_LOADED = "Could not load the side pane layout: could not read";

const panes = [
	{
		pane: "sidebar",
		shortcut: "j",
		narrow: "ArrowLeft",
		widen: "ArrowRight",
		floor: 112,
		widthKey: "left_pane_width",
		collapsedKey: "left_pane_collapsed",
	},
	{
		pane: "detail pane",
		shortcut: "k",
		narrow: "ArrowRight",
		widen: "ArrowLeft",
		floor: 200,
		widthKey: "right_pane_width",
		collapsedKey: "right_pane_collapsed",
	},
] as const;

let app: RestoredApp;

beforeEach(() => {
	app = RestoredApp.withOneTab();
});

describe(App, () => {
	describe.each(panes)("$pane", (side) => {
		it("keeps the focus on its divider when its shortcut collapses it", async () => {
			app.start();
			await repliesShown();
			const divider = paneDivider(side.pane);
			divider.focus();

			await fireEvent.keyDown(divider, { key: side.shortcut, metaKey: true });

			expect(paneDivider(side.pane)).toHaveFocus();
		});

		it("reopens at its floor after a step reopened it and a step closed it", async () => {
			app.start();
			await repliesShown();
			const divider = paneDivider(side.pane);
			await fireEvent.keyDown(divider, { key: side.narrow });
			await pressCommandWith(side.shortcut);
			await fireEvent.keyDown(divider, { key: side.widen });
			await fireEvent.keyDown(divider, { key: side.narrow });

			await pressCommandWith(side.shortcut);

			expect(paneWidth(side.pane)).toBe(side.floor);
		});

		it("saves the width a step leaves it at", async () => {
			app.savePreferences({ [side.widthKey]: 300 });
			app.start();
			await repliesShown();

			await fireEvent.keyDown(paneDivider(side.pane), { key: side.narrow });

			expect(app.host.sent("prefs_set")).toEqual([
				{ key: side.widthKey, value: 292 },
			]);
		});

		it("keeps and reports a width it could not save", async () => {
			app.savePreferences({ [side.widthKey]: 300 });
			app.refusePreferenceWrite(side.widthKey);
			app.start();
			await repliesShown();

			await fireEvent.keyDown(paneDivider(side.pane), { key: side.narrow });
			await repliesShown();

			expect(screen.getByText(`${NOT_SAVED} ${side.widthKey}`)).toBeVisible();
			expect(paneWidth(side.pane)).toBe(292);
		});

		it("stays collapsed and reports a collapse it could not save", async () => {
			app.refusePreferenceWrite(side.collapsedKey);
			app.start();
			await repliesShown();

			await pressCommandWith(side.shortcut);
			await repliesShown();

			expect(
				screen.getByText(`${NOT_SAVED} ${side.collapsedKey}`),
			).toBeVisible();
			expect(paneWidth(side.pane)).toBe(0);
		});

		it("keeps the width a step leaves it at when the saved width arrives later", async () => {
			const read = app.holdPreferenceRead(side.widthKey);
			app.start();
			await read.entered;
			await repliesShown();
			const before = paneWidth(side.pane);

			await fireEvent.keyDown(paneDivider(side.pane), { key: side.narrow });
			read.release(300);
			await repliesShown();

			expect(paneWidth(side.pane)).toBe(before - 8);
		});

		it("stays collapsed when the saved state arrives after its shortcut", async () => {
			const read = app.holdPreferenceRead(side.collapsedKey);
			app.start();
			await read.entered;
			await repliesShown();

			await pressCommandWith(side.shortcut);
			read.release(false);
			await repliesShown();

			expect(paneWidth(side.pane)).toBe(0);
		});
	});

	describe("side panes", () => {
		it("saves the sidebar's width once for a drag", async () => {
			app.savePreferences({ left_pane_width: 300 });
			app.start();
			await repliesShown();

			await fireEvent.mouseDown(paneDivider("sidebar"), { clientX: 1000 });
			await fireEvent.mouseMove(window, { clientX: 1010 });
			await fireEvent.mouseMove(window, { clientX: 1020 });
			await fireEvent.mouseMove(window, { clientX: 1030 });
			await fireEvent.mouseUp(window);

			expect(app.host.sent("prefs_set")).toEqual([
				{ key: "left_pane_width", value: 330 },
			]);
		});

		it.each([
			"left_pane_width",
			"right_pane_width",
			"left_pane_collapsed",
			"right_pane_collapsed",
			"review_left_pane_collapsed",
		])(
			"open at their default widths and report a %s they could not load",
			async (key) => {
				app.refusePreferenceRead(key);

				app.start();
				await repliesShown();

				expect(screen.getByText(`${NOT_LOADED} ${key}`)).toBeVisible();
				expect(paneWidth("sidebar")).toBe(DEFAULT_SIDEBAR_WIDTH);
				expect(paneWidth("detail pane")).toBe(DEFAULT_DETAIL_PANE_WIDTH);
			},
		);
	});

	describe("side panes in review", () => {
		beforeEach(() => {
			app.reviews.seed(REPO_A, openReview());
		});

		it("open on the reviews' own collapsed state", async () => {
			app.savePreferences({ review_left_pane_collapsed: true });
			app.start();

			await app.enterReviewOfCommits();

			expect(reviewsList()).toBeNull();
		});

		it("leave the graph's sidebar collapsed", async () => {
			app.savePreferences({
				left_pane_collapsed: true,
				review_left_pane_collapsed: true,
			});
			app.start();
			await app.enterReviewOfCommits();
			await pressCommandWith("j");

			await app.leaveReview();

			expect(paneWidth("sidebar")).toBe(0);
		});

		it("open the reviews' sidebar with its shortcut", async () => {
			app.savePreferences({ review_left_pane_collapsed: true });
			app.start();
			await app.enterReviewOfCommits();

			await pressCommandWith("j");
			await repliesShown();

			expect(reviewsList()).toBeVisible();
		});

		it("leave the graph's sidebar preference alone when the reviews are dragged closed", async () => {
			app.start();
			await app.enterReviewOfCommits();

			await fireEvent.mouseDown(paneDivider("sidebar"), { clientX: 1000 });
			await fireEvent.mouseMove(window, { clientX: 700 });
			await fireEvent.mouseUp(window);

			expect(app.host.sent("prefs_set")).toContainEqual({
				key: "review_left_pane_collapsed",
				value: true,
			});
			expect(app.savedPreference("left_pane_collapsed")).toBeUndefined();
		});

		it("leave the graph's detail pane open through its shortcut", async () => {
			app.start();
			await app.enterReviewOfCommits();

			await pressCommandWith("k");
			await app.leaveReview();

			expect(paneWidth("detail pane")).toBe(DEFAULT_DETAIL_PANE_WIDTH);
		});

		it("keep the reviews' sidebar collapsed and report a collapse they could not save", async () => {
			app.refusePreferenceWrite("review_left_pane_collapsed");
			app.start();
			await app.enterReviewOfCommits();

			await pressCommandWith("j");
			await repliesShown();

			expect(
				screen.getByText(`${NOT_SAVED} review_left_pane_collapsed`),
			).toBeVisible();
			expect(reviewsList()).toBeNull();
		});

		it("keep the reviews' sidebar collapsed when the saved state arrives after its shortcut", async () => {
			const read = app.holdPreferenceRead("review_left_pane_collapsed");
			app.start();
			await read.entered;
			await app.enterReviewOfCommits();

			await pressCommandWith("j");
			read.release(false);
			await repliesShown();

			expect(reviewsList()).toBeNull();
		});
	});
});
