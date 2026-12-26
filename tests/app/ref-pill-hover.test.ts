import { tick } from "svelte";
import { afterEach, describe, expect, it } from "vitest";

import { teardown } from "./harness/index.js";
import { openTwoRefs } from "./histories/two-refs.js";

describe("ref pills", () => {
	afterEach(teardown);

	it("lists every ref of the commit under a hovered overflow badge", async () => {
		const app = await openTwoRefs();

		await app.refPills.hoverOverflowBadge("main");

		expect(app.refPills.hoveredRefs()).toEqual(["main", "topic"]);
	});

	it("lists every ref of the commit under a hovered pill", async () => {
		const app = await openTwoRefs();

		await app.refPills.hover("main");
		await tick();

		expect(app.refPills.hoveredRefs()).toEqual(["main", "topic"]);
	});

	it("keeps the list open while the pointer moves from the badge into it", async () => {
		const app = await openTwoRefs();
		await app.refPills.hoverOverflowBadge("main");

		app.refPills.leaveOverflowBadge("main");
		app.refPills.enterHoveredRefs();
		app.advanceBy(50);
		await tick();

		expect(app.refPills.hoveredRefs()).toEqual(["main", "topic"]);
	});

	it("closes the list 50ms after the pointer leaves the badge for elsewhere", async () => {
		const app = await openTwoRefs();
		await app.refPills.hoverOverflowBadge("main");

		app.refPills.leaveOverflowBadge("main");
		app.advanceBy(49);
		await tick();
		expect(app.refPills.hoveredRefs()).toEqual(["main", "topic"]);

		app.advanceBy(1);
		await tick();
		expect(app.refPills.hoveredRefs()).toBeNull();
	});

	it("leaves keyboard focus on the commit list when a pill is pressed", async () => {
		const app = await openTwoRefs();

		await app.refPills.press("main");

		expect(app.repo.commitListHasFocus()).toBe(true);
	});

	it("leaves keyboard focus on the commit list when a listed ref is pressed", async () => {
		const app = await openTwoRefs();
		await app.refPills.hoverOverflowBadge("main");

		app.refPills.pressHoveredRef("topic");

		expect(app.repo.commitListHasFocus()).toBe(true);
	});

	it("opens the ref's menu on a right click of its pill", async () => {
		const app = await openTwoRefs();

		await app.refPills.openMenu("main");

		expect(app.contextMenu.items().map((item) => item.label)).toEqual([
			"Rename…",
			"Delete",
		]);
	});
});
