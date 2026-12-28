import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { buttonNamed } from "../../__tests__/helpers/button-named.js";
import { PATH } from "../../__tests__/helpers/changed-file.js";
import {
	COMMITTED,
	composerHost,
	linesTaken,
	ShownComposer,
	threadOn,
	wholeFileTaken,
} from "../../__tests__/helpers/diff/shown-composer.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import CommentComposer from "./CommentComposer.svelte";

describe(CommentComposer, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = composerHost();
	});

	describe("submitting", () => {
		it("sends the comment with the lines it is about", async () => {
			const captured = linesTaken(11, 12);
			const composer = await ShownComposer.show({ captured });

			await composer.submit("ship it");

			expect(host.sent("add_thread")).toEqual([
				{
					path: "/repo",
					text: "ship it",
					delivery: "send",
					...threadOn(captured),
				},
			]);
			expect(composer.closes).toBe(1);
		});

		it("sends a comment on the whole file as about the whole file", async () => {
			const captured = wholeFileTaken();
			const composer = await ShownComposer.show({ captured });

			await composer.submit("split this file");

			expect(host.sent("add_thread")).toEqual([
				{
					path: "/repo",
					text: "split this file",
					delivery: "send",
					...threadOn(captured),
				},
			]);
		});

		it("sends a comment on the whole current file as about the whole file", async () => {
			const composer = await ShownComposer.show({
				captured: wholeFileTaken(),
				target: { ...COMMITTED, kind: "current_file", commitOid: null },
			});

			await composer.submit("split this file");

			expect(host.sent("add_current_file_thread")).toMatchObject([
				{ filePath: PATH, startLine: 1, endLine: 3, wholeFile: true },
			]);
		});

		it.each([
			["Cmd+Enter", { metaKey: true }],
			["Ctrl+Enter", { ctrlKey: true }],
		])("sends on %s", async (_keys, modifier) => {
			const composer = await ShownComposer.show();
			await composer.write("ship it");

			await composer.pressEnter(modifier);

			expect(host.count("add_thread")).toBe(1);
		});

		it("leaves a plain Enter to the comment's next line", async () => {
			const composer = await ShownComposer.show();
			await composer.write("first line");

			await composer.pressEnter();

			expect(host.count("add_thread")).toBe(0);
		});

		it("keeps the comment and says why when it is refused", async () => {
			host.refuses("add_thread", {
				code: "git_error",
				message: "backend refused",
			});
			const composer = await ShownComposer.show();

			await composer.submit("worth keeping");

			expect(errorsShown()).toEqual([
				"Could not add the comment: backend refused",
			]);
			expect(composer.field).toHaveValue("worth keeping");
			expect(composer.closes).toBe(0);
		});
	});

	describe("Add Comment", () => {
		it.each([
			["empty", ""],
			["only spaces", "   "],
		])("is off while the comment is %s", async (_state, text) => {
			const composer = await ShownComposer.show();

			await composer.write(text);

			expect(buttonNamed("Add Comment")).toBeDisabled();
		});

		it("is on once the comment says something", async () => {
			const composer = await ShownComposer.show();

			await composer.write("looks good");

			expect(buttonNamed("Add Comment")).toBeEnabled();
		});

		it("is off, keys included, while the view takes no comment", async () => {
			const composer = await ShownComposer.show({ canSubmit: false });
			await composer.write("hidden comment");

			await composer.pressEnter({ metaKey: true });

			expect(buttonNamed("Add Comment")).toBeDisabled();
			expect(host.count("add_thread")).toBe(0);
		});
	});

	describe("a batch", () => {
		it("starts with the comment held back from the agent", async () => {
			const composer = await ShownComposer.show({ activeReview: aReview() });
			await composer.write("ship it");

			await press("Start a Batch");

			expect(host.sent("add_thread")).toMatchObject([{ delivery: "hold" }]);
		});

		describe("already started", () => {
			const activeReview = aReview({ pending_count: 2 });

			it("takes the comment as well", async () => {
				const composer = await ShownComposer.show({ activeReview });
				await composer.write("ship it");

				await press("Add to Batch");

				expect(host.sent("add_thread")).toMatchObject([{ delivery: "hold" }]);
			});

			it("leaves no way to send the comment alone", async () => {
				const composer = await ShownComposer.show({ activeReview });

				await composer.write("ship it");

				expect(
					screen.queryByRole("button", { name: "Add Comment" }),
				).toBeNull();
				expect(
					screen.queryByRole("button", { name: "Start a Batch" }),
				).toBeNull();
			});
		});
	});

	describe("while the comment is on its way", () => {
		it.each([
			{ sentBy: "Add Comment", other: "Start a Batch" },
			{ sentBy: "Start a Batch", other: "Add Comment" },
		])(
			"keeps $sentBy busy when the composer is redrawn",
			async ({ sentBy, other }) => {
				host.holdNextReply("add_thread");
				const composer = await ShownComposer.show();
				await composer.write("one comment");
				await press(sentBy);

				composer.leave();
				await composer.comeBack();

				expect(buttonNamed(sentBy)).toHaveAttribute("aria-busy", "true");
				expect(buttonNamed(other)).toBeDisabled();
			},
		);

		it("sends it once however often it is submitted", async () => {
			host.holdNextReply("add_thread");
			const composer = await ShownComposer.show();
			await composer.submit("one comment");
			composer.leave();
			await composer.comeBack();

			await composer.pressEnter({ metaKey: true });

			expect(host.count("add_thread")).toBe(1);
		});

		it("frees the composer once it arrived", async () => {
			const sent = host.holdNextReply("add_thread");
			const composer = await ShownComposer.show();
			await composer.submit("one comment");

			sent.release();
			await repliesShown();

			expect(buttonNamed("Add Comment")).not.toHaveAttribute(
				"aria-busy",
				"true",
			);
			expect(composer.closes).toBe(1);
		});
	});
});
