import { onTestFinished, vi } from "vitest";

/** Has the page run on `platform` until the test ends. */
export function runOnPlatform(platform: string): void {
	const spy = vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
	onTestFinished(() => {
		spy.mockRestore();
	});
}
