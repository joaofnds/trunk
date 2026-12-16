import { afterEach, describe, expect, it, vi } from "vitest";
import { ReactiveListManager } from "./ReactiveListManager.svelte.js";

describe("the list's total height", () => {
	afterEach(() => {
		vi.unstubAllGlobals();
	});

	it("takes every item height set during an update once it ends", () => {
		const manager = new ReactiveListManager({ itemLength: 10, itemHeight: 20 });

		manager.startDynamicUpdate();
		manager.itemHeight = 24;
		manager.itemHeight = 30;
		manager.endDynamicUpdate();

		expect(manager.totalHeight).toBe(300);
	});

	it("keeps following the item height after an update ends", () => {
		const frames: FrameRequestCallback[] = [];
		vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
			frames.push(callback);
			return frames.length;
		});
		vi.stubGlobal("cancelAnimationFrame", () => {});
		const manager = new ReactiveListManager({ itemLength: 10, itemHeight: 20 });

		manager.startDynamicUpdate();
		manager.itemHeight = 24;
		manager.itemHeight = 30;
		manager.endDynamicUpdate();
		manager.itemHeight = 40;
		for (const frame of frames.splice(0)) frame(0);

		expect(manager.totalHeight).toBe(400);
	});
});
