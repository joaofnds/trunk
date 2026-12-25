import {
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { pressIconButton } from "./drivers/dom.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** Everything a second runner would have to load to drive the application. */
const HARNESS_ROOTS = [
	"tests/app/harness",
	"tests/app/drivers",
	"tests/app/fakes",
];

/** The harness roots plus the tests themselves. */
const SUITE_ROOTS = ["tests/app"];

const VITEST_IMPORT = /\bfrom\s+["']vitest["']|require\(["']vitest["']\)/;
const IPC_MOCK = /\bvi\.mock\b/;
const MENU_API =
	/\bfrom\s+["']@tauri-apps\/api\/menu["']|import\(["']@tauri-apps\/api\/menu["']\)/;

const SHOWN_AS_TREE = "tree_view_enabled";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "one" },
		{ step: "commit", message: "First" },
	],
};

describe("each test", () => {
	let previous: { repo: string; home: string };

	afterEach(teardown);

	it("commits into a repository of its own", async () => {
		const app = await setup({ repo: ONE_COMMIT });
		previous = { repo: app.repo.path, home: app.home };
		await app.repo.open();
		writeFileSync(join(app.repo.path, "b.txt"), "b");
		await app.events.externalChange(app.repo.path);
		app.elapse();
		await app.staging.open();
		await app.staging.stageEverything();

		await app.staging.commit("From the first test");

		await expect(
			app.elapseUntil("the new commit", () => {
				const rows = app.repo.commitRows();
				return rows[0] === "From the first test" ? rows : null;
			}),
		).resolves.toEqual(["From the first test", "First"]);
	});

	it("sees nothing of the test that ran before it", async () => {
		const app = await setup({ repo: ONE_COMMIT });

		await app.repo.open();

		expect(app.repo.commitRows()).toEqual(["First"]);
		expect(app.repo.path).not.toBe(previous.repo);
		expect(existsSync(previous.home)).toBe(false);
	});

	it("saves a setting whose last save the test before it never let through", async () => {
		const closed = await setup({ repo: ONE_COMMIT });
		await closed.repo.open();
		const save = closed.holdNextCommand("prefs_set", { key: SHOWN_AS_TREE });
		await pressIconButton("Switch to tree view", document);
		await save.entered();
		await teardown();
		const app = await setup({ repo: ONE_COMMIT });
		await app.repo.open();

		await pressIconButton("Switch to tree view", document);
		await app.settled();

		await expect(app.readPref(SHOWN_AS_TREE)).resolves.toBe(true);
	});
});

describe("a developer whose git ignores every file", () => {
	let developer: string;

	beforeEach(() => {
		developer = mkdtempSync(join(tmpdir(), "trunk-developer-"));
		mkdirSync(join(developer, "git"), { recursive: true });
		writeFileSync(join(developer, "git/ignore"), "*\n");
		vi.stubEnv("XDG_CONFIG_HOME", developer);
	});

	afterEach(async () => {
		vi.unstubAllEnvs();
		await teardown();
		rmSync(developer, { recursive: true, force: true });
	});

	it("still sees the test's new file as a change", async () => {
		const app = await setup({ repo: ONE_COMMIT });
		await app.repo.open();
		writeFileSync(join(app.repo.path, "b.txt"), "b");
		await app.events.externalChange(app.repo.path);
		app.elapse();
		await app.staging.open();

		await expect(
			waitFor(
				"the new file's row",
				() => app.staging.unstagedFiles().at(0) ?? null,
			),
		).resolves.toBe("A b.txt");
	});
});

describe("the harness", () => {
	it("imports nothing from vitest", () => {
		expect(sourcesMatching(VITEST_IMPORT)).toEqual([]);
	});

	it("reaches for no IPC mock", () => {
		expect(sourcesMatching(IPC_MOCK)).toEqual([]);
	});

	it("drives the native menu without importing its API", () => {
		expect(sourcesMatching(MENU_API, SUITE_ROOTS)).toEqual([]);
	});
});

function sourcesMatching(
	pattern: RegExp,
	roots: string[] = HARNESS_ROOTS,
): string[] {
	return roots
		.flatMap(sourcesUnder)
		.filter((path) => pattern.test(readFileSync(path, "utf8")));
}

function sourcesUnder(root: string): string[] {
	return readdirSync(root, { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile() && entry.name.endsWith(".ts"))
		.map((entry) => join(entry.parentPath, entry.name));
}
