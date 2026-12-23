import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { mismatch } from "./baseline.js";
import { CAPTURES_AT_ONCE } from "./captures.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { stagingPanel } from "./staging-panel-driver.js";

/** The narrowest the detail pane gets (`DETAIL_PANE` in
 *  src/lib/repo/side-panes.svelte.ts), where a footer's buttons have least room. */
const DETAIL_PANE_FLOOR = 200;

describe.concurrent("staging panel footers at the detail pane's floor", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({
			// kitchen-sink is only the warm-up's repository.
			cases: ["01-commit-message", "10-nested-conflict", "kitchen-sink"],
			// One page for each test vitest runs at once, since a test that waits
			// for a page spends its own timeout waiting.
			pages: CAPTURES_AT_ONCE,
			runsUsersGit: true,
		});
		// The pages would otherwise take their first capture at once,
		// inside the tests' own timeouts, and a runner's first capture costs
		// several times a later one (docs/visual-regression.md).
		await harness.warmUp();
	});

	afterAll(() => suite.teardown());

	test.for([DETAIL_PANE_FLOOR, 320])(
		"keeps the commit mode targets fixed at %i pixels",
		async (width, context) => {
			const repo: RepoSpec = {
				steps: [
					{ step: "file", path: "base.txt", content: "base" },
					{ step: "commit", message: "base" },
					{ step: "file", path: "base.txt", content: "change" },
				],
			};

			await harness.open(
				context,
				stagingPanel(repo, { width }),
				async (panel) => {
					const committing = await panel.commitTargets();
					const aboveSubject = await panel.modesSitAboveSubject();
					await panel.commitWithoutSubject();
					const invalid = await panel.commitTargets();
					await panel.chooseMode("Stash");
					const stashing = await panel.commitTargets();
					await panel.chooseMode("Amend");
					const amending = await panel.commitTargets();

					expect(await panel.width()).toBe(width);
					expect(aboveSubject).toBe(true);
					expect(invalid).toEqual(committing);
					expect(stashing).toEqual(committing);
					expect(amending).toEqual(committing);
				},
			);
		},
	);

	test("keeps a collapsed section's filtered action visible under a full unstaged list", async (context) => {
		const files = Array.from({ length: 24 }, (_, i) => ({
			step: "file" as const,
			path: `file-${i}.ts`,
			content: "change",
		}));
		const repo: RepoSpec = {
			steps: [
				{ step: "file", path: "base.txt", content: "base" },
				{ step: "commit", message: "base" },
				...files,
			],
		};

		await harness.open(
			context,
			stagingPanel(repo, { width: DETAIL_PANE_FLOOR, windowHeight: 600 }),
			async (panel) => {
				const staged = panel.stagedFile("file-0.ts");
				await panel.openFilter();
				await panel.filterBy("^file-0.ts$");
				await panel.press("Stage 1 match");
				await panel.filterBy("file-");
				await staged.waitFor({ signal: context.signal });

				await panel.pressPast("Unstage 1 match");

				expect(await staged.isVisible()).toBe(false);
				expect(await panel.width()).toBe(DETAIL_PANE_FLOOR);
				expect(await panel.stagedHeader("Unstage 1 match")).toEqual({
					titleFits: true,
					actionShows: true,
				});
			},
		);
	});

	async function expectBaseline(name: string, capture: Buffer): Promise<void> {
		const reason = await mismatch(name, capture, (baseline, actual) =>
			harness.difference(baseline, actual),
		);

		expect(reason).toBeNull();
	}

	test("draws a stopped rebase's footer as its baseline shows", async (context) => {
		const capture = await harness.open(
			context,
			stagingPanel("03-conflict-merge", {
				width: DETAIL_PANE_FLOOR,
				rebaseOnto: "feature",
			}),
			(panel) => panel.captureFooter("rebase-footer"),
		);

		await expectBaseline(
			`staging-footer__rebase__detail-${DETAIL_PANE_FLOOR}px`,
			capture,
		);
	});

	test("draws a stopped merge's footer as its baseline shows", async (context) => {
		const capture = await harness.open(
			context,
			stagingPanel("nested-conflict", { width: DETAIL_PANE_FLOOR }),
			(panel) => panel.captureFooter("merge-footer"),
		);

		await expectBaseline(
			`staging-footer__merge__detail-${DETAIL_PANE_FLOOR}px`,
			capture,
		);
	});
});
