/// <reference types="vitest/config" />

import { availableParallelism } from "node:os";
import { env } from "node:process";
import { fileURLToPath } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/postcss";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig, type Plugin } from "vite";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

const macOSBundle = env.TAURI_ENV_PLATFORM === "darwin";
const classicStartup: Plugin = {
	name: "classic-startup",
	apply: "build",
	transformIndexHtml: {
		order: "post",
		handler(html, { chunk }) {
			if (!chunk) return html;

			// Vite puts even an IIFE entry in a module script in the head.
			const entry = Array.from(
				html.matchAll(/<script\b[^>]*\bsrc="([^"]+)"[^>]*><\/script>/g),
			).find((script) => script[1].endsWith(`/${chunk.fileName}`));
			if (!entry) throw new Error("Missing production entry script");

			return {
				html: html.replace(entry[0], ""),
				tags: [{ tag: "script", attrs: { src: entry[1] }, injectTo: "body" }],
			};
		},
	},
};

// What the drive build runs in place of a plugin that reaches the user's screen.
const driveStandIns = new Map(
	[
		["@tauri-apps/plugin-dialog", "./src/drive-dialog.ts"],
		["@tauri-apps/plugin-opener", "./src/drive-opener.ts"],
	].map(([plugin, standIn]) => [
		plugin,
		fileURLToPath(new URL(standIn, import.meta.url)),
	]),
);
const standInForPlugins: Plugin = {
	name: "drive-stand-ins",
	apply: "build",
	enforce: "pre",
	resolveId(source, importer) {
		const standIn = driveStandIns.get(source);
		return standIn && standIn !== importer ? standIn : null;
	},
};
const driveBuild = env.VITE_TRUNK_DRIVE === "1";

export default defineConfig({
	plugins: [
		svelte(),
		svelteTesting(),
		macOSBundle && classicStartup,
		driveBuild && standInForPlugins,
	],
	build: macOSBundle
		? {
				cssCodeSplit: false,
				modulePreload: false,
				rolldownOptions: {
					output: {
						format: "iife",
						codeSplitting: false,
						// Deferred view callbacks run after document.currentScript clears.
						intro: "const __trunkEntryUrl = document.currentScript.src;",
					},
					transform: {
						define: {
							"import.meta.resolve": "undefined",
							"import.meta.url": "__trunkEntryUrl",
						},
					},
				},
			}
		: undefined,
	css: {
		postcss: {
			// Scan only the frontend tree for class candidates — the repo root
			// also holds src-tauri/target, which is not source and is huge.
			plugins: [
				tailwindcss({ base: new URL("./src", import.meta.url).pathname }),
			],
		},
	},
	clearScreen: false,
	server: {
		port: 1420,
		strictPort: true,
		host: host || false,
		hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
		watch: {
			ignored: ["**/src-tauri/**", "**/.boris/**"],
		},
		// `just measure` serves the measurement page from this same server, so
		// proxying the host bridge keeps the page same-origin with it. Nothing
		// listens on 8732 during an ordinary `just dev`, where the route is
		// simply never requested.
		proxy: {
			"/bridge": {
				target: "http://127.0.0.1:8732",
				rewrite: (path) => path.replace(/^\/bridge/, ""),
			},
		},
	},
	test: {
		// A test that mounts the whole app takes well under a second alone and
		// several while a build beside it holds the cores.
		testTimeout: 20_000,
		// Each file has a global scope of its own in a process it shares. A process
		// grows with every file it has run, so without a limit the run takes twice
		// the memory (docs/performance-patterns.md).
		pool: "vmForks",
		vmMemoryLimit: "600MB",
		maxWorkers: Math.min(availableParallelism(), 8),
		projects: [
			{
				extends: true,
				test: {
					name: "app",
					include: ["src/**/*.test.ts"],
					environment: "jsdom",
					setupFiles: ["./vitest-setup.ts"],
					// jsdom lays nothing out, but it does cascade declared values, so a
					// component's own stylesheet has to be injected for getComputedStyle to
					// see rules that live in a `<style>` block rather than an inline `style`
					// attribute.
					css: { include: [/\.svelte/] },
				},
			},
			{
				extends: true,
				test: {
					name: "scripts",
					include: ["scripts/**/*.test.ts"],
					environment: "node",
					pool: "forks",
				},
			},
		],
		coverage: {
			provider: "v8",
			reporter: ["text", "lcov", "html"],
			reportsDirectory: "./coverage",
			include: ["src/**/*.ts", "src/**/*.svelte"],
			exclude: ["src/**/*.test.ts"],
			// Floors sit just under the measured numbers so they catch a
			// regression, not ordinary churn. Raise them when they get slack.
			thresholds: {
				statements: 89,
				branches: 84,
				functions: 90,
				lines: 91,
			},
		},
	},
});
