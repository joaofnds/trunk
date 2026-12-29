import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeMergeSides,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import {
	output,
	paintedOutput,
	typeOutput,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import { sidesOf } from "../../__tests__/helpers/merge/merge-sides.js";
import type { HeldReply } from "../../__tests__/helpers/next-replies.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { CommandError } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";
import MergeEditor from "./MergeEditor.svelte";

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
});

describe(MergeEditor, () => {
	describe("when the conflict cannot be loaded", () => {
		it.each<[CommandError["code"], string]>([
			["binary_conflict", "logo.png is binary"],
			["delete_conflict", "logo.png was deleted on one side"],
			["link_conflict", "logo.png is a symbolic link on one side"],
		])(
			"says why and offers no Retry for a %s, which a reload returns again",
			async (code, message) => {
				host.refuses("get_merge_sides", { code, message });

				await host.open();

				expect(screen.getByRole("alert")).toHaveTextContent(message);
				expect(
					screen.getByRole("button", { name: "Close merge editor" }),
				).toBeEnabled();
				expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
				expect(host.closed).toBe(0);
			},
		);

		it("puts git's reason under what failed", async () => {
			host.refuses("get_merge_sides", {
				code: "git_error",
				message: "object not found",
			});

			await host.open();

			expect(screen.getByText("Could not load this conflict")).toBeVisible();
			expect(screen.getByText("object not found")).toBeVisible();
		});

		it("closes when the file is no longer conflicted", async () => {
			host.refuses("get_merge_sides", {
				code: "not_conflicted",
				message: "logo.png has no conflict",
			});

			await host.open();

			expect(host.closed).toBe(1);
		});

		it("starts a retried load unresolved, as the first load does", async () => {
			host.refuses("get_merge_sides", {
				code: "git_error",
				message: "index locked",
			});
			await host.open();
			host.holds(makeMergeSides());

			await press("Retry");

			expect(output()).toHaveValue("line 1\n");
		});
	});

	describe("while the sides of the next file are on their way", () => {
		let next: HeldReply<"get_merge_sides">;

		beforeEach(async () => {
			host.seedResponse("highlight_merge_output", {});
			host.holds(sidesOf(mergedRegion("first file")));
			await host.open({ filePath: pathKey("old.ts") });
			await typeOutput("draft for old.ts");
			next = host.holdNextReply("get_merge_sides");
			await host.showFile("new.ts");
		});

		it("keeps the file on screen as it was", () => {
			expect(screen.queryByText("Loading merge editor…")).toBeNull();
			expect(screen.getByLabelText("Path actions for old.ts")).toBeVisible();
			expect(screen.getAllByText("first file")).toHaveLength(2);
			expect(output()).toHaveValue("draft for old.ts");
			expect(paintedOutput()).toHaveTextContent("draft for old.ts");
		});

		it("takes no input", () => {
			const editor = screen.getByRole("region", { name: "Merge editor" });

			expect(output()).toHaveAttribute("readonly");
			expect(editor).toHaveAttribute("aria-busy", "true");
			expect(editor.inert).toBe(true);
		});

		it("colors the output as the file it belongs to", async () => {
			host.scheduler.flush();
			await repliesShown();

			expect(host.sent("highlight_merge_output").at(-1)).toEqual({
				filePath: "old.ts",
				text: "draft for old.ts",
			});
		});

		it("shows the next file once they arrive", async () => {
			next.release(sidesOf(mergedRegion("second file")));
			await repliesShown();

			expect(screen.getByLabelText("Path actions for new.ts")).toBeVisible();
			expect(output()).toHaveValue("second file");
			expect(output()).not.toHaveAttribute("readonly");
		});
	});

	it("shows the text of the next file before its colors arrive", async () => {
		host.holdsFiles({
			"a.ts": sidesOf(mergedRegion("first file")),
			"b.ts": sidesOf(mergedRegion("next file")),
		});
		await host.open({ filePath: pathKey("a.ts") });
		host.holdNextReply("highlight_merge_output");

		await host.showFile("b.ts");

		expect(paintedOutput().textContent).toBe("next file\u200b");
	});

	it("keeps a refusal on screen until the next conflict opens", async () => {
		host.refuses("get_merge_sides", {
			code: "binary_conflict",
			message: "binary.png is binary",
		});
		await host.open({ filePath: pathKey("binary.png") });
		const refusal = screen.getByText(
			"binary.png is binary, so resolve it outside the merge editor.",
		);
		const next = host.holdNextReply("get_merge_sides");
		await host.showFile("new.ts");
		expect(refusal).toBeVisible();
		expect(screen.queryByText("Loading merge editor…")).toBeNull();

		next.release(sidesOf(mergedRegion("second file")));
		await repliesShown();

		expect(output()).toHaveValue("second file");
		expect(refusal).not.toBeInTheDocument();
	});

	describe("when a newer file is asked for before the first one answers", () => {
		let old: HeldReply<"get_merge_sides">;
		let newer: HeldReply<"get_merge_sides">;

		beforeEach(async () => {
			old = host.holdNextReply("get_merge_sides");
			newer = host.holdNextReply("get_merge_sides");
			await host.open({ filePath: pathKey("old.ts") });
			await host.showFile("new.ts");
		});

		it("ignores the refusal of the earlier file", async () => {
			old.reject({ code: "not_conflicted", message: "resolved" });
			newer.reject({ code: "git_error", message: "index locked" });
			await repliesShown();

			expect(screen.getByText("index locked")).toBeVisible();
			expect(host.closed).toBe(0);
		});

		it("shows the newer file though the earlier one answers last", async () => {
			newer.release(makeMergeSides("new file"));
			await repliesShown();
			old.release(makeMergeSides("old file"));
			await repliesShown();

			expect(screen.getByRole("button", { name: /new file/ })).toBeVisible();
			expect(screen.queryByRole("button", { name: /old file/ })).toBeNull();
		});
	});
});
