import { tick } from "svelte";
import { onTestFinished, vi } from "vitest";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";

/** How tall the list is, so a history of a few hundred commits scrolls. */
export const WINDOW_HEIGHT = 200;

/** Gives the page a layout until the test ends, its list `viewportHeight` tall. */
export function layOutWindow({ viewportHeight = WINDOW_HEIGHT } = {}): void {
	installDomPolyfills({ viewportHeight });
	onTestFinished(restoreDomPolyfills);
}

/** Holds every frame until the test draws one with the function it returns. */
export function drawFramesByHand(): () => Promise<void> {
	vi.useFakeTimers({
		toFake: ["requestAnimationFrame", "cancelAnimationFrame"],
	});
	onTestFinished(() => {
		vi.useRealTimers();
	});

	return async () => {
		vi.advanceTimersToNextFrame();
		await tick();
	};
}

/** Moves `viewport` when it is told to scroll, as an engine does. */
export function followScrolls(viewport: HTMLElement): void {
	viewport.scrollTo = (options?: ScrollToOptions | number, y?: number) => {
		const top = typeof options === "number" ? y : options?.top;
		if (top === undefined) return;

		viewport.scrollTop = top;
		viewport.dispatchEvent(new Event("scroll"));
	};
}

/** Where the list scrolls to put `row` in the middle of the window. */
export function centreOf(row: number): number {
	return row * ROW_HEIGHT - WINDOW_HEIGHT / 2 + ROW_HEIGHT / 2;
}
