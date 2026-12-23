import { screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewComparisons } from "../../__tests__/helpers/repo-view-comparisons.js";
import {
	hunkless,
	loadedFile,
} from "../../__tests__/helpers/repo-view-host.js";
import { toasts } from "../../lib/toast.svelte.js";

let host: RepoViewComparisons;

beforeEach(() => {
	host = new RepoViewComparisons();
	host.install();
});

afterEach(() => host.dispose());

describe("RepoView comparison swap", () => {
	it("reverses the base and target and reads their changed files", async () => {
		await host.openComparison();
		host.seedComparison([hunkless("reversed")]);

		await host.swap();

		expect(await screen.findByText("reversed.txt")).toBeVisible();
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/third change.*first change/,
		);
		expect(host.comparedPairs).toHaveLength(2);
		expect(host.comparedPairs.at(-1)).toEqual({
			path: "/repo",
			baseOid: "third",
			targetOid: "first",
		});
	});

	it("returns to the anchor and reports why the reversed list failed", async () => {
		await host.openForwardDiff();
		const list = host.holdNextReply("list_compare_files");
		await host.swap();
		await list.entered;

		list.reject({ code: "git_error", message: "missing commit" });

		expect(await screen.findByText("first.txt")).toBeVisible();
		expect(screen.queryByTestId("compare-header")).toBeNull();
		expect(screen.queryByText("forward diff")).toBeNull();
		expect(toasts.items.map(({ message }) => message)).toEqual([
			"missing commit",
		]);
	});

	it("shows the open file's diff for the reversed pair", async () => {
		await host.openForwardDiff();
		const diff = host.holdNextReply("diff_compare_file");

		await host.swap();

		expect(await diff.entered).toMatchObject({
			baseOid: "third",
			targetOid: "first",
			filePath: "shared.txt",
		});
		diff.release([loadedFile("shared", "reversed diff")]);
		expect(await screen.findByText("reversed diff")).toBeVisible();
	});

	it("keeps the original header and diff together until the reversed diff loads", async () => {
		await host.openForwardDiff();
		const diff = host.holdNextReply("diff_compare_file");

		await host.swap();
		await diff.entered;
		await repliesShown();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/first change.*third change/,
		);
		expect(screen.getByText("forward diff")).toBeVisible();
		expect(screen.queryByText("Loading diff…")).toBeNull();
		diff.release([loadedFile("shared", "reversed diff")]);
		expect(await screen.findByText("reversed diff")).toBeVisible();
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/third change.*first change/,
		);
	});

	it("reopens a renamed file under its old name", async () => {
		await host.openComparison([
			{ ...hunkless("new"), old_path: "old.txt", status: "Renamed" },
		]);
		await host.openComparisonFile("new", "forward diff");
		host.seedComparison([
			{ ...hunkless("old"), old_path: "new.txt", status: "Renamed" },
		]);
		const diff = host.holdNextReply("diff_compare_file");

		await host.swap();

		expect(await diff.entered).toMatchObject({ filePath: "old.txt" });
		diff.release([loadedFile("old", "old path content")]);
		expect(await screen.findByText("old path content")).toBeVisible();
	});

	it("returns to the original direction when clicked again before the first swap lands", async () => {
		await host.openComparison();
		const first = host.holdNextReply("list_compare_files");
		await host.swap();
		await first.entered;
		host.seedComparison([hunkless("restored")]);

		await host.swap();
		await screen.findByText("restored.txt");
		first.release([hunkless("obsolete")]);
		await repliesShown();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/first change.*third change/,
		);
		expect(screen.getByText("restored.txt")).toBeVisible();
		expect(screen.queryByText("obsolete.txt")).toBeNull();
		expect(host.comparedPairs.at(-1)).toEqual({
			path: "/repo",
			baseOid: "first",
			targetOid: "third",
		});
	});

	it("ignores the previous pair's full file after a swap", async () => {
		const view = await host.openForwardDiff();
		const forward = host.holdNextReply("diff_compare_file");
		await view.rerender({ contentMode: "full" });
		await forward.entered;
		host.seedResponse("diff_compare_file", [
			loadedFile("shared", "reversed diff"),
		]);
		await host.swap();
		await screen.findByText("reversed diff");

		forward.release([loadedFile("shared", "late forward file")]);
		await repliesShown();

		expect(screen.getByText("reversed diff")).toBeVisible();
		expect(screen.queryByText("late forward file")).toBeNull();
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/third change.*first change/,
		);
	});

	it("keeps the file picked while the reversed list loads", async () => {
		const files = [hunkless("initial"), hunkless("next")];
		await host.openComparison(files);
		await host.openComparisonFile("initial", "initial content");
		const list = host.holdNextReply("list_compare_files");
		await host.swap();
		await list.entered;

		await host.openComparisonFile("next", "forward content");
		const diff = host.holdNextReply("diff_compare_file");
		list.release(files);

		expect(await diff.entered).toMatchObject({
			filePath: "next.txt",
			baseOid: "third",
			targetOid: "first",
		});
		diff.release([loadedFile("next", "reversed content")]);
		expect(await screen.findByText("reversed content")).toBeVisible();
		expect(screen.queryByText("initial content")).toBeNull();
	});

	it("reports a failed reversed diff without showing the previous direction", async () => {
		await host.openForwardDiff();
		const diff = host.holdNextReply("diff_compare_file");
		await host.swap();
		await diff.entered;

		diff.reject({ code: "git_error", message: "swap diff failed" });

		expect(await screen.findByText("Could not load diff")).toBeVisible();
		expect(screen.getByText("swap diff failed")).toBeVisible();
		expect(screen.queryByText("forward diff")).toBeNull();
	});
});
