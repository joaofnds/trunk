import { spawnSync } from "node:child_process";
import {
	chmodSync,
	mkdtempSync,
	readdirSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	onTestFinished,
	test,
	vi,
} from "vitest";
import {
	AbandonedTest,
	askForNever,
	showHeading,
	waitForNever,
} from "./abandoned-test.js";
import { SuiteHarness } from "./harness.js";
import { RecordedOutput } from "./recorded-output.js";

const STALLED_BUILD = "#!/usr/bin/env node\nsetInterval(() => {}, 60_000);\n";

const ONE_CASE_ONE_PAGE = { cases: ["kitchen-sink"], pages: 1 };

describe(SuiteHarness, () => {
	let temporary: string;
	let fixtures: string;

	beforeEach(() => {
		fixtures = mkdtempSync(join(tmpdir(), "trunk-suite-harness-fixtures-"));
		writeFileSync(join(fixtures, "fixtures"), STALLED_BUILD, { mode: 0o755 });
		vi.stubEnv("TRUNK_FIXTURES", join(fixtures, "fixtures"));

		temporary = mkdtempSync(join(tmpdir(), "trunk-suite-harness-"));
		vi.stubEnv("TMPDIR", temporary);
	});

	afterEach(() => {
		vi.unstubAllEnvs();
		chmodSync(temporary, 0o700);
		for (const pid of processesNaming(temporary)) {
			process.kill(Number(pid), "SIGKILL");
		}
		rmSync(temporary, { recursive: true, force: true });
		rmSync(fixtures, { recursive: true, force: true });
	});

	test("draws on the browser's own animation frames", async () => {
		const suite = new SuiteHarness(process.stderr);
		onTestFinished(() => suite.teardown());
		const harness = await suite.start({ cases: [], pages: 1 });

		const source = await harness.open(
			new AbandonedTest(),
			async ({ page }) => page,
			(page) => page.evaluate(() => requestAnimationFrame.toString()),
		);

		expect(source).toContain("[native code]");
	});

	describe("when a test is abandoned", () => {
		let output: RecordedOutput;
		let suite: SuiteHarness;
		beforeEach(() => {
			output = new RecordedOutput();
			suite = new SuiteHarness(output);
		});
		afterEach(() => suite.teardown());

		test("names the requests of the page that had no answer", async () => {
			const harness = await suite.start({ cases: [], pages: 1 });
			const abandoned = new AbandonedTest();

			await harness.open(abandoned, askForNever, async () =>
				abandoned.abandon(),
			);

			expect(abandoned.notes.join("\n")).toMatch(/GET http.*\/never-answered/);
		});

		test("prints what its page showed", async () => {
			const harness = await suite.start({ cases: [], pages: 1 });
			const abandoned = new AbandonedTest();
			await harness.open(abandoned, showHeading("Half drawn"), async () =>
				abandoned.abandon(),
			);

			await suite.teardown();

			expect(output.text).toContain('heading "Half drawn"');
		});

		test("prints the step it was on", async () => {
			const harness = await suite.start({ cases: [], pages: 1 });
			const abandoned = new AbandonedTest();

			const stopped = harness.open(abandoned, waitForNever, async (wait) => {
				const waiting = wait();
				abandoned.abandon();
				await waiting;
			});

			await expect(stopped).rejects.toThrow();
			expect(output.text).toMatch(/abandoned at:\n.*\n.*abandoned-test\.ts/);
		});

		test("ends the step it was on", async () => {
			const harness = await suite.start({ cases: [], pages: 1 });
			const abandoned = new AbandonedTest();

			const stopped = harness.open(abandoned, waitForNever, async (wait) => {
				const waiting = wait();
				abandoned.abandon();
				await waiting;
			});

			await expect(stopped).rejects.toThrow("closed");
		});

		test("leaves the next test a page of its own", async () => {
			const harness = await suite.start({ cases: [], pages: 1 });
			const abandoned = new AbandonedTest();
			const stopped = harness
				.open(abandoned, waitForNever, async (wait) => {
					const waiting = wait();
					abandoned.abandon();
					await waiting;
				})
				.catch(() => undefined);
			await abandoned.ended;

			const loaded = await harness.open(
				new AbandonedTest(),
				async ({ page }) => page,
				(page) => page.evaluate(() => document.readyState),
			);

			expect(loaded).toBe("complete");
			await stopped;
		});
	});

	describe("when torn down while its fixture builds run", () => {
		test("leaves no fixture repositories or builds behind", async () => {
			const suite = new SuiteHarness(process.stderr);
			void suite.start(ONE_CASE_ONE_PAGE);

			await suite.teardown();

			expect(fixtureRepositoriesIn(temporary)).toEqual([]);
			expect(processesNaming(temporary)).toEqual([]);
		});

		test("rejects the start it stopped", async () => {
			const suite = new SuiteHarness(process.stderr);
			const starting = suite.start(ONE_CASE_ONE_PAGE);

			await suite.teardown();

			await expect(starting).rejects.toBeInstanceOf(DOMException);
			await expect(starting).rejects.toHaveProperty("name", "AbortError");
		});

		test("fails when it cannot delete the fixture repositories", async () => {
			const suite = new SuiteHarness(process.stderr);
			void suite.start(ONE_CASE_ONE_PAGE);
			chmodSync(temporary, 0o500);

			await expect(suite.teardown()).rejects.toBeInstanceOf(AggregateError);
		});
	});
});

function fixtureRepositoriesIn(directory: string): string[] {
	return readdirSync(directory).filter((entry) =>
		entry.startsWith("trunk-visual-"),
	);
}

function processesNaming(directory: string): string[] {
	// Without LC_ALL, pgrep fails where any program's arguments are not UTF-8.
	const found = spawnSync("pgrep", ["-f", directory], {
		encoding: "utf8",
		env: { ...process.env, LC_ALL: "C" },
	});
	if (found.status === 1) return [];

	if (found.status !== 0) throw new Error(`pgrep failed: ${found.stderr}`);

	return found.stdout.split("\n").filter(Boolean);
}
