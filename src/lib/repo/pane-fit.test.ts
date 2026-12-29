import { describe, expect, it } from "vitest";
import {
	detailPaneWidths,
	sidebarWidths,
} from "../../__tests__/helpers/repo/pane-widths.js";
import { fitPanes } from "./pane-fit.js";

describe(fitPanes, () => {
	it("draws each pane at its width while both fit beside the center's floor", () => {
		const fit = fitPanes({
			width: 1280,
			centerFloor: 400,
			left: sidebarWidths(220),
			right: detailPaneWidths(280),
		});

		expect([fit.left.drawn, fit.right.drawn]).toEqual([220, 280]);
	});

	it("narrows both panes in proportion to their width above their floors", () => {
		const fit = fitPanes({
			width: 830,
			centerFloor: 400,
			left: sidebarWidths(280),
			right: detailPaneWidths(300),
		});

		expect([fit.left.drawn, fit.right.drawn]).toEqual([180, 250]);
	});

	it("draws both panes at their floors when even those leave the center less than its floor", () => {
		const fit = fitPanes({
			width: 600,
			centerFloor: 400,
			left: sidebarWidths(220),
			right: detailPaneWidths(280),
		});

		expect([fit.left.drawn, fit.right.drawn]).toEqual([80, 200]);
	});

	it("draws a pane narrower than its floor at its floor", () => {
		const fit = fitPanes({
			width: 1280,
			centerFloor: 400,
			left: sidebarWidths(60),
			right: detailPaneWidths(280),
		});

		expect(fit.left.drawn).toBe(80);
	});

	it("gives a closed pane's room to the other", () => {
		const fit = fitPanes({
			width: 900,
			centerFloor: 400,
			left: sidebarWidths(220, { open: false }),
			right: detailPaneWidths(600),
		});

		expect([fit.left.drawn, fit.right.drawn]).toEqual([0, 500]);
	});

	it("lets a resize take a pane up to what the other pane and the center's floor leave", () => {
		const fit = fitPanes({
			width: 1000,
			centerFloor: 400,
			left: sidebarWidths(220),
			right: detailPaneWidths(280),
		});

		expect([fit.left.max, fit.right.max]).toEqual([320, 380]);
	});

	it("lets a resize take a pane up to its ceiling in a wide row", () => {
		const fit = fitPanes({
			width: 2400,
			centerFloor: 400,
			left: sidebarWidths(220),
			right: detailPaneWidths(280),
		});

		expect([fit.left.max, fit.right.max]).toEqual([600, 700]);
	});

	it("keeps a pane's max at its floor when the row leaves it less", () => {
		const fit = fitPanes({
			width: 500,
			centerFloor: 400,
			left: sidebarWidths(220),
			right: detailPaneWidths(280),
		});

		expect([fit.left.max, fit.right.max]).toEqual([80, 200]);
	});
});
