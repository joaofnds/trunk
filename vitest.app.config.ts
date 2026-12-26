/// <reference types="vitest/config" />

import { fileURLToPath } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/postcss";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vite";

// The application harness suite: the real Svelte tree in jsdom, `invoke` routed
// to a real Rust host. Separate from `vite.config.ts` so `just vitest` never
// waits on a Rust artifact and the harness stays out of the frontend coverage
// denominator.
export default defineConfig({
	plugins: [svelte({ configFile: false }), svelteTesting()],
	css: {
		postcss: {
			plugins: [
				tailwindcss({
					base: fileURLToPath(new URL("./src", import.meta.url)),
				}),
			],
		},
	},
	test: {
		include: ["tests/app/**/*.test.ts"],
		globalSetup: ["tests/app/global-setup.ts"],
		setupFiles: ["tests/app/setup.ts"],
		environment: "jsdom",
		// Inject every component's stylesheet, and the app sheet that carries the
		// utilities, so getComputedStyle can answer which elements scroll. jsdom lays
		// nothing out, but it does cascade declared values, and a scroll container
		// is a declared value.
		css: { include: [/\.svelte/, /src\/app\.css$/] },
		// Threads share the compile of the whole Svelte tree between files, which
		// each worker of the default forks pool repeats.
		pool: "threads",
		// Booting the real application costs far more than a component mount, so
		// the default of 5 s is too short on a busy machine.
		testTimeout: 20_000,
		hookTimeout: 20_000,
		// As long as the harness's own waits.
		expect: { poll: { timeout: 5_000 } },
	},
});
