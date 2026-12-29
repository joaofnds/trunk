import { redefineUntilTestEnds } from "./replace-until-test-ends.js";

export function runOnPlatform(platform: string): void {
	redefineUntilTestEnds(navigator, "platform", { get: () => platform });
}
