import { fireEvent } from "@testing-library/svelte";
import { onTestFinished, vi } from "vitest";
import { SHOW_DELAY_MS } from "../../lib/tooltip.js";

/** Holds the page's clock until the test ends, so a pointer rests on an element
 *  for as long as the test says, and takes down a tooltip left showing. */
export function holdTooltips(): void {
	vi.useFakeTimers();
	onTestFinished(() => {
		document.querySelector(".tooltip-pop")?.remove();
		vi.useRealTimers();
	});
}

/** What the tooltip reads once the pointer has rested on `trigger`, or null when
 *  none shows. */
export async function tooltipOver(trigger: Element): Promise<string | null> {
	await fireEvent.mouseEnter(trigger);
	await vi.advanceTimersByTimeAsync(SHOW_DELAY_MS);

	return document.querySelector(".tooltip-pop")?.textContent ?? null;
}
