import { onTestFinished } from "vitest";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";

export const WINDOW_HEIGHT = 200;

export function layOutWindow({ viewportHeight = WINDOW_HEIGHT } = {}): void {
	installDomPolyfills({ viewportHeight });
	onTestFinished(restoreDomPolyfills);
}

export function followScrolls(viewport: HTMLElement): void {
	viewport.scrollTo = (options?: ScrollToOptions | number, y?: number) => {
		const top = typeof options === "number" ? y : options?.top;
		if (top === undefined) return;

		viewport.scrollTop = top;
		viewport.dispatchEvent(new Event("scroll"));
	};
}

export function centreOf(row: number): number {
	return row * ROW_HEIGHT - WINDOW_HEIGHT / 2 + ROW_HEIGHT / 2;
}
