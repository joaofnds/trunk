import { describe, expect, it } from "vitest";
import { isShippedCode, isSource, isTestCode } from "./file-kinds.js";

describe(isTestCode, () => {
	it.each([
		"src/App.test.ts",
		"src/__tests__/helpers/factories.ts",
		"tests/app/harness/index.ts",
		"scripts/release.test.ts",
	])("holds %s", (path) => {
		expect(isTestCode(path)).toBe(true);
	});

	it.each([
		"src/lib/invoke.ts",
		"scripts/release.ts",
		"src-tauri/tests/suite/remote.rs",
	])("leaves out %s", (path) => {
		expect(isTestCode(path)).toBe(false);
	});
});

describe(isSource, () => {
	it.each([
		"src/App.svelte",
		"src/app.css",
		"src/App.test.ts",
		"src-tauri/git/src/refs.rs",
		"src-tauri/tests/suite/remote.rs",
		"tests/app/harness/index.ts",
		"scripts/contrast/contrast.ts",
	])("holds %s", (path) => {
		expect(isSource(path)).toBe(true);
	});

	it.each(["docs/release.md", "scripts/ratchet.json"])(
		"leaves out %s",
		(path) => {
			expect(isSource(path)).toBe(false);
		},
	);
});

describe(isShippedCode, () => {
	it.each([
		"src/lib/repo/repo-workspace.svelte.ts",
		"src/components/tabs/TabBar.svelte",
		"src-tauri/git/src/graph/lanes.rs",
		"scripts/ratchet.ts",
	])("covers %s", (path) => {
		expect(isShippedCode(path)).toBe(true);
	});

	it.each([
		"src/lib/toast.test.ts",
		"src/__tests__/helpers/graph/graph-render.ts",
		"tests/app/harness/host-client.ts",
		"src-tauri/src/file_diff/word_diff/tests.rs",
		"src-tauri/git/src/graph/tests/shapes.rs",
		"src-tauri/src/history/file_history/engine_tests.rs",
		"src-tauri/git/src/test_repo.rs",
		"src-tauri/tests/suite/reading_order.rs",
		"src-tauri/fixtures/src/cases/stash_lanes.rs",
		"src/lib/command-replies.ts",
		"docs/design-system.md",
	])("leaves out %s", (path) => {
		expect(isShippedCode(path)).toBe(false);
	});
});
