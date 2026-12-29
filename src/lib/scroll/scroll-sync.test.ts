import { describe, expect, it } from "vitest";
import { createHorizontalScrollSync } from "./scroll-sync.js";

describe(createHorizontalScrollSync, () => {
	it("mirrors one column's scrollLeft to every other registered column", () => {
		const sync = createHorizontalScrollSync();
		const first = document.createElement("div");
		const second = document.createElement("div");
		const third = document.createElement("div");
		sync(first);
		sync(second);
		sync(third);

		first.scrollLeft = 42;
		first.dispatchEvent(new Event("scroll"));

		expect(second.scrollLeft).toBe(42);
		expect(third.scrollLeft).toBe(42);
	});

	it("leaves the source where it is when a mirrored column reports only the offset it was given", () => {
		const sync = createHorizontalScrollSync();
		const first = document.createElement("div");
		const second = document.createElement("div");
		sync(first);
		sync(second);
		first.scrollLeft = 10;
		first.dispatchEvent(new Event("scroll"));
		first.scrollLeft = 20;

		second.dispatchEvent(new Event("scroll"));

		expect(first.scrollLeft).toBe(20);
	});

	it("still follows a mirrored column the user scrolls on", () => {
		const sync = createHorizontalScrollSync();
		const first = document.createElement("div");
		const second = document.createElement("div");
		sync(first);
		sync(second);
		first.scrollLeft = 10;
		first.dispatchEvent(new Event("scroll"));

		second.scrollLeft = 30;
		second.dispatchEvent(new Event("scroll"));

		expect(first.scrollLeft).toBe(30);
	});

	it("follows a mirrored column the user scrolls back to the offset it was given", () => {
		const sync = createHorizontalScrollSync();
		const first = document.createElement("div");
		const second = document.createElement("div");
		sync(first);
		sync(second);
		first.scrollLeft = 50;
		first.dispatchEvent(new Event("scroll"));
		second.dispatchEvent(new Event("scroll"));
		second.scrollLeft = 80;
		second.dispatchEvent(new Event("scroll"));

		second.scrollLeft = 50;
		second.dispatchEvent(new Event("scroll"));

		expect(first.scrollLeft).toBe(50);
	});

	it("leaves a column alone once it has gone", () => {
		const sync = createHorizontalScrollSync();
		const first = document.createElement("div");
		const second = document.createElement("div");
		sync(first);
		const leave = sync(second);

		leave();
		first.scrollLeft = 10;
		first.dispatchEvent(new Event("scroll"));

		expect(second.scrollLeft).toBe(0);
	});

	it("keeps instances isolated: columns of one sync never move another's", () => {
		const syncA = createHorizontalScrollSync();
		const syncB = createHorizontalScrollSync();
		const first = document.createElement("div");
		const second = document.createElement("div");
		syncA(first);
		syncB(second);

		first.scrollLeft = 7;
		first.dispatchEvent(new Event("scroll"));

		expect(second.scrollLeft).toBe(0);
	});
});
