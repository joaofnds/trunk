import { defineConfig } from "vitest/config";
import { CAPTURES_AT_ONCE } from "./tests/visual/captures.js";

export default defineConfig({
	test: {
		include: ["tests/visual/**/*.test.ts"],
		globalSetup: ["tests/visual/global-setup.ts"],
		environment: "node",
		testTimeout: 20_000,
		hookTimeout: 60_000,
		// Short of the test's own limit, so a poll that runs out says what it saw.
		expect: { poll: { timeout: 15_000 } },
		maxConcurrency: CAPTURES_AT_ONCE,
	},
});
