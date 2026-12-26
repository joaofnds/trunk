import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import type { MarkdownCommentDriver } from "./markdown-comment-driver.js";
import { markdownDiff } from "./markdown-comment-driver.js";

const FILE = "README.md";
const PARAGRAPHS = Array.from(
	{ length: 64 },
	(_, index) => `Paragraph ${index + 1}.`,
);
const LONG_DRAFT = Array.from(
	{ length: 60 },
	(_, index) => `Draft ${index + 1}.`,
).join("\n\n");
const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: "initial.txt", content: "base\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: `# A heading\n\n${PARAGRAPHS.join("\n\n")}\n`,
		},
	],
};

const DEPLOYMENT = "Verify the published artifacts.";
const HUNK_DRAFT = "Can we link to the release workflow?";
const guide = (first: string, second: string) =>
	`# Guide\n\n## Deployment\n\n${first}\n\n${second}\n\n## Resources\n\nSee the runbook.\n`;
const EDITED_GUIDE: RepoSpec = {
	steps: [
		{
			step: "file",
			path: FILE,
			content: guide("Old paragraph one.", "Old paragraph two."),
		},
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: guide("Deploy with the release workflow.", DEPLOYMENT).replace(
				"## Resources\n\n",
				"## Resources\n\n\n",
			),
		},
	],
};

const frontMatterGuide = (paragraph: string) =>
	`---\ntitle: Guide\n---\n## Deployment\n${paragraph}\n\n## Resources\n\nSee the runbook.\n`;
const EDITED_FRONT_MATTER_GUIDE: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: frontMatterGuide("Old paragraph.") },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: frontMatterGuide(DEPLOYMENT) },
	],
};

const checklist = (items: string) =>
	`# Checklist\n\n${items}\n\nSee the runbook.\n`;
const GROWN_LIST: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: checklist("- Build") },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: checklist("- Build\n- Sign\n- Notarize\n- Publish"),
		},
	],
};

describe("comments on rendered Markdown", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test.for(["File", "Hunk"] as const)(
		"leaves room around the %s actions",
		async (scope, context) => {
			await harness.open(
				context,
				markdownDiff(EDITED_GUIDE, FILE),
				async (diff) => {
					const layout = await diff.actionGroupLayout(scope);

					expect(layout).toMatchObject({
						sharedSurface: true,
						flatButtons: true,
						topInset: 2,
						bottomInset: 2,
						gaps: [4, 4],
						gapsAreInactive: true,
						targets: Array.from({ length: 3 }, () => ({
							width: 24,
							height: 24,
						})),
					});
				},
			);
		},
	);

	test("keeps Close beside the File actions on desktop", async (context) => {
		await harness.open(
			context,
			markdownDiff(EDITED_GUIDE, FILE),
			async (diff) => {
				const layout = await diff.actionGroupLayout("File");
				expect(layout.closeBesideActions).toBe(true);
			},
		);
	});

	test("keeps each block level with its counterpart side by side", async (context) => {
		await harness.open(
			context,
			markdownDiff(GROWN_LIST, FILE),
			async (diff) => {
				await diff.showRendered("See the runbook.");
				await diff.showSplit();

				const rows = await diff.splitRows();

				expect(rows.old).toHaveLength(3);
				expect(rows.old).toEqual(rows.new);
			},
		);
	});

	test("keeps the actions clear of the right edge in a narrow split diff", async (context) => {
		await harness.open(
			context,
			markdownDiff(EDITED_GUIDE, FILE),
			async (diff) => {
				await diff.showSplit();
				await diff.narrowDiffPane(320);

				const file = await diff.actionGroupLayout("File");
				expect(file.endInset).toBeGreaterThanOrEqual(8);
				expect(await diff.actionGroupLayout("Hunk")).toMatchObject({
					endInset: 12,
					topInset: 2,
					bottomInset: 2,
				});
			},
		);
	});

	test.for([
		{ layout: "inline", setLayout: () => {} },
		{
			layout: "split",
			setLayout: (diff: MarkdownCommentDriver) => diff.showSplit(),
		},
	])(
		"keeps a hunk draft by its change in $layout Rendered",
		async ({ layout, setLayout }, context) => {
			await harness.open(
				context,
				markdownDiff(EDITED_GUIDE, FILE),
				async (diff) => {
					await setLayout(diff);
					const range = await diff.commentOnHunk();
					expect(range).toContain("Comments on lines");
					await diff.write(HUNK_DRAFT);

					await diff.showRendered("Resources");

					expect(await diff.renderedLayout()).toBe(layout);
					expect(await diff.composerBetween(DEPLOYMENT, "Resources")).toBe(
						true,
					);
					expect(await diff.rangeLabel()).toBe(range);
					expect(await diff.draft()).toBe(HUNK_DRAFT);
				},
			);
		},
	);

	test("places the hunk draft below its change after YAML front matter", async (context) => {
		await harness.open(
			context,
			markdownDiff(EDITED_FRONT_MATTER_GUIDE, FILE),
			async (diff) => {
				await diff.commentOnHunk();
				await diff.showRendered("Resources");

				expect(await diff.composerBetween(DEPLOYMENT, "Resources")).toBe(true);
			},
		);
	});

	test("opens a multiline composer beside independently scrollable Markdown", async (context) => {
		await harness.open(context, markdownDiff(REPO, FILE), async (diff) => {
			await diff.showRendered("Paragraph 64.");

			await diff.commentOnFile();

			expect(await diff.writerLines()).toBeGreaterThanOrEqual(2);
			expect(await diff.headingAndActionsFit()).toBe(true);
			const cardTop = await diff.cardTop();
			expect(await diff.readMarkdownToEnd()).toBeGreaterThan(0);
			expect(await diff.cardTop()).toBe(cardTop);
		});
	});

	test("keeps a long draft and its actions reachable in a short split preview", async (context) => {
		await harness.open(context, markdownDiff(REPO, FILE), async (diff) => {
			await diff.showSplit();
			await diff.showRendered("Paragraph 64.");
			expect(await diff.showsSplit()).toBe(true);

			await diff.resize(480, 320);
			await diff.commentOnFile();
			await diff.write(LONG_DRAFT);

			expect(await diff.writerLines()).toBeGreaterThanOrEqual(2);
			expect(await diff.headingAndActionsFit()).toBe(true);

			await diff.resize(360, 240);
			const cardTop = await diff.cardTop();
			expect(await diff.readMarkdownToEnd()).toBeGreaterThan(0);
			expect(await diff.cardTop()).toBe(cardTop);
			expect(await diff.readDraftToEnd()).toBeGreaterThan(0);
			expect(await diff.reachFooterActions()).toBeGreaterThan(0);
			expect(await diff.wrapsActionsWithoutClipping()).toBe(true);
			expect(await diff.previewDraftToEnd("Draft 60.")).toBeGreaterThan(0);
			await diff.returnToWriting();
			expect(await diff.draft()).toBe(LONG_DRAFT);

			await diff.submit();

			expect(await diff.threads()).toEqual([
				expect.objectContaining({
					text: LONG_DRAFT,
					whole_file: true,
					anchor: expect.objectContaining({
						file_path: FILE,
						side: "New",
						source: "FullFile",
						start_line: 1,
						end_line: 129,
					}),
				}),
			]);
		});
	});

	test("cancels a typed draft without closing the rendered file or storing a comment", async (context) => {
		await harness.open(context, markdownDiff(REPO, FILE), async (diff) => {
			await diff.showRendered("Paragraph 64.");

			await diff.commentOnFile();
			await diff.write("Discard this draft.");
			await diff.cancel();

			expect(await diff.threads()).toEqual([]);
		});
	});
});
