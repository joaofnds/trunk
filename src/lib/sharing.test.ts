import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { LISTENER_PORT, SHARING_PORT, UNMAP_COMMAND } from "./sharing.js";

/** The number a Rust source under `src-tauri/src` gives the item `pattern` matches. */
function backend(path: string, pattern: RegExp): number {
	const source = readFileSync(
		resolve(process.cwd(), "src-tauri/src", path),
		"utf8",
	);
	const found = source.match(pattern);
	if (found?.[1] === undefined) throw new Error(`${pattern} not in ${path}`);
	return Number(found[1]);
}

describe("sharing's ports", () => {
	it("serve the sharing port the backend maps", () => {
		expect(SHARING_PORT).toBe(
			backend("serve/mod.rs", /pub const SERVE_PORT: u16 = (\d+);/),
		);
	});

	it("reach the listener on the port the backend's listener answers on", () => {
		expect(LISTENER_PORT).toBe(
			backend(
				"sharing/agent.rs",
				/macro_rules! listener_port \{\s*\(\) => \{\s*(\d+)/,
			),
		);
	});
});

describe("UNMAP_COMMAND", () => {
	it("removes only the sharing port's root handler, the one in Trunk's way", () => {
		expect(UNMAP_COMMAND).toBe(
			"tailscale serve --https=47801 --set-path=/ off",
		);
	});
});
