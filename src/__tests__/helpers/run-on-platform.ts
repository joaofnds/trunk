import { onTestFinished, vi } from "vitest";

export function runOnPlatform(platform: string): void {
	const spy = vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
	onTestFinished(() => {
		spy.mockRestore();
	});
}
