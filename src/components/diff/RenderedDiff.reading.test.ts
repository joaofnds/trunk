import { render, screen } from "@testing-library/svelte";
import { flushSync, tick } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import {
	aDocument,
	betweenCommits,
	documentReading,
	mountRendered,
	renderedDiffProps,
	showRendered,
} from "../../__tests__/helpers/diff/rendered-diff.js";
import { RENDERED_DIFF } from "../../__tests__/helpers/diff-parts.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { atTop } from "../../lib/diff/diff-reading-place.svelte.js";
import RenderedDiff from "./RenderedDiff.svelte";

const READ = "render_markdown_diff";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(RenderedDiff, () => {
	it("says why the document cannot be read", async () => {
		host.refuses(READ, { code: "git_error", message: "README.md is binary" });

		render(RenderedDiff, {
			props: renderedDiffProps(),
			context: clockContext(),
		});

		expect(await screen.findByText("README.md is binary")).toBeVisible();
	});

	it("reads a document that failed again on Retry", async () => {
		host.seedResponse(READ, documentReading("alpha"));
		host.refusesNext(READ, { code: "git_error", message: "object not found" });
		mountRendered();
		await repliesShown();

		await press("Retry");

		expect(screen.getByText("alpha")).toBeVisible();
		expect(screen.queryByRole("alert")).toBeNull();
	});

	it("opens as far down as it is asked to, once it is read", async () => {
		host.seedResponse(READ, documentReading("alpha"));

		mountRendered({ startAt: { ...atTop(), renderedTop: 240 } });
		await repliesShown();

		const viewport = screen
			.getByText("alpha")
			.closest<HTMLElement>(RENDERED_DIFF);
		expect(viewport?.scrollTop).toBe(240);
	});

	it("reads nothing again for another way to lay the document out", async () => {
		const { rerender } = await showRendered(host, documentReading("alpha"));

		await rerender({ layoutMode: "split" });
		await rerender({ contentMode: "hunk" });
		await rerender({ wordWrap: true });
		await repliesShown();

		const [first, ...repeats] = host.sent(READ);
		expect(repeats).toEqual(repeats.map(() => first));
	});

	describe("when what it shows changes", () => {
		beforeEach(() => {
			host.seedResponse(READ, documentReading("alpha"));
		});

		it("reads the same document again as the repository changes", async () => {
			const props = mountRendered();
			await repliesShown();

			props.refreshToken = 1;
			flushSync();

			const [first, ...later] = host.sent(READ);
			expect(later).toEqual([first]);
		});

		it("reads nothing as the repository changes between two commits", async () => {
			const props = mountRendered({ sides: betweenCommits("babe", "cafe") });
			await repliesShown();

			props.refreshToken = 1;
			flushSync();

			expect(host.count(READ)).toBe(1);
		});

		it("reads another file between the same two commits", async () => {
			const props = mountRendered({ sides: betweenCommits("babe", "cafe") });
			await repliesShown();

			props.selectedPath = "OTHER.md";
			flushSync();

			expect(host.sent(READ)).toMatchObject([
				{ filePath: "README.md" },
				{ filePath: "OTHER.md" },
			]);
		});

		it("reads nothing as the word wrap turns", async () => {
			const props = mountRendered();
			await repliesShown();

			props.wordWrap = true;
			flushSync();

			expect(host.count(READ)).toBe(1);
		});

		it("reads what the file was called before a rename", async () => {
			const props = mountRendered();
			await repliesShown();

			props.oldPath = "OLD.md";
			flushSync();

			expect(host.sent(READ)).toMatchObject([
				{ filePath: "README.md", oldPath: null },
				{ filePath: "README.md", oldPath: "OLD.md" },
			]);
		});

		it("reads the document with its whitespace changes left out", async () => {
			const props = mountRendered();
			await repliesShown();

			props.ignoreWhitespace = true;
			flushSync();

			expect(host.sent(READ)).toMatchObject([
				{ ignoreWhitespace: false },
				{ ignoreWhitespace: true },
			]);
		});

		it("reads the document folded to another number of context lines", async () => {
			const props = mountRendered({ contextLines: 3 });
			await repliesShown();

			props.contextLines = 4;
			flushSync();

			expect(host.sent(READ)).toMatchObject([
				{ contextLines: 3 },
				{ contextLines: 4 },
			]);
		});
	});

	describe("while a read is under way", () => {
		it("says the document is loading until it is there", async () => {
			const reading = host.holdNextReply(READ);
			mountRendered();
			await reading.entered;
			const underWay = screen.getByRole("status").textContent?.trim();

			reading.release(documentReading("alpha"));

			expect(await screen.findByText("alpha")).toBeVisible();
			expect(underWay).toBe("Loading diff…");
			expect(screen.queryByRole("status")).toBeNull();
		});

		it("keeps the document on screen when the repository changed", async () => {
			host.seedResponse(READ, documentReading("alpha"));
			const props = mountRendered();
			await repliesShown();
			host.holdNextReply(READ);

			props.refreshToken = 1;
			flushSync();

			expect(screen.getByText("alpha")).toBeVisible();
		});

		it("reads once more for every change that came meanwhile", async () => {
			const scheduler = new FakeScheduler();
			host.seedResponse(READ, aDocument());
			const props = mountRendered({}, scheduler);
			await repliesShown();
			const reading = host.holdNextReply(READ);
			props.refreshToken = 1;
			await tick();
			props.refreshToken = 2;
			await tick();
			props.refreshToken = 3;
			await tick();
			const whileReading = host.count(READ);

			reading.release(aDocument());
			await vi.waitFor(() => expect(scheduler.pending).toBe(1));
			scheduler.advanceBy(200);

			expect(whileReading).toBe(2);
			expect(host.count(READ)).toBe(3);
		});

		it.each([
			{ change: "file", props: { selectedPath: "OTHER.md" } },
			{ change: "commit", props: { sides: betweenCommits("base", "other") } },
			{ change: "base", props: { sides: betweenCommits("other", "target") } },
			{
				change: "direction of the comparison",
				props: { sides: betweenCommits("target", "base") },
			},
			{ change: "name before a rename", props: { oldPath: "OLD.md" } },
			{ change: "whitespace setting", props: { ignoreWhitespace: true } },
		])("hides the document of another $change", async ({ props }) => {
			const { rerender } = await showRendered(
				host,
				documentReading("previous"),
				{ sides: betweenCommits("base", "target") },
			);
			const reading = host.holdNextReply(READ);

			await rerender(props);
			await reading.entered;

			expect(screen.queryByText("previous")).toBeNull();
			reading.release(documentReading("selected"));
			expect(await screen.findByText("selected")).toBeVisible();
		});

		it("shows the document again on the way back to it", async () => {
			const { rerender } = await showRendered(
				host,
				documentReading("first file"),
				{ sides: betweenCommits("parent", "commit") },
			);
			const reading = host.holdNextReply(READ);
			await rerender({ selectedPath: "OTHER.md" });
			await reading.entered;

			await rerender({ selectedPath: "README.md" });
			reading.release(documentReading("other file"));
			await repliesShown();

			expect(screen.getByText("first file")).toBeVisible();
			expect(host.count(READ)).toBe(2);
		});

		it("never shows the document of a file left before its reply", async () => {
			const scheduler = new FakeScheduler();
			const left = host.holdNextReply(READ);
			host.seedResponse(READ, documentReading("selected"));
			const props = mountRendered({ selectedPath: "LEFT.md" }, scheduler);
			props.selectedPath = "SELECTED.md";
			await tick();

			left.release(documentReading("left"));
			await vi.waitFor(() => expect(scheduler.pending).toBe(1));
			const beforeTheNextRead = screen.queryByText("left");
			scheduler.advanceBy(200);

			expect(await screen.findByText("selected")).toBeVisible();
			expect(beforeTheNextRead).toBeNull();
			expect(screen.queryByText("left")).toBeNull();
		});
	});
});
