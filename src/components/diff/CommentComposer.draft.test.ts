import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	COMMITTED,
	composerHost,
	draftOn,
	linesTaken,
	ShownComposer,
	wholeFileTaken,
} from "../../__tests__/helpers/diff/shown-composer.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import CommentComposer from "./CommentComposer.svelte";

const LEFT = "half typed, then quit";

describe(CommentComposer, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = composerHost();
	});

	describe("a draft left behind", () => {
		it.each([
			["lines", linesTaken(11, 12)],
			["the whole file", wholeFileTaken()],
		])("comes back to a comment on the same %s", async (_scope, captured) => {
			host.seedResponse("get_draft", draftOn(captured, LEFT));

			const composer = await ShownComposer.show({ captured });

			expect(composer.field).toHaveValue(LEFT);
		});

		it("stays out of a comment on the lines of the file it was about whole", async () => {
			const captured = wholeFileTaken();
			host.seedResponse("get_draft", draftOn(captured, LEFT));

			const composer = await ShownComposer.show({
				captured: { ...captured, wholeFile: false },
			});

			expect(composer.field).toHaveValue("");
		});

		it("stays out of a comment on another file", async () => {
			const captured = linesTaken(11, 12);
			const elsewhere = { ...captured.lines, file_path: "src/other.ts" };
			host.seedResponse(
				"get_draft",
				draftOn({ ...captured, lines: elsewhere }, LEFT),
			);

			const composer = await ShownComposer.show({ captured });

			expect(composer.field).toHaveValue("");
		});

		it("stays out of a comment on the same lines of another commit", async () => {
			const captured = linesTaken(11, 12);
			host.seedResponse("get_draft", draftOn(captured, LEFT));

			const composer = await ShownComposer.show({
				captured,
				target: { ...COMMITTED, commitOid: "def456" },
			});

			expect(composer.field).toHaveValue("");
		});

		it("is deleted when the comment is cancelled", async () => {
			host.seedResponse("get_draft", draftOn(linesTaken(11, 12), LEFT));
			await ShownComposer.show();

			await press("Cancel");

			expect(host.count("delete_draft")).toBe(1);
		});
	});

	describe("saving the draft", () => {
		it("waits for a pause in the typing", async () => {
			const composer = await ShownComposer.show();

			await composer.write("half a thought");

			expect(host.count("save_draft")).toBe(0);
		});

		it.each([
			["lines", linesTaken(11, 12)],
			["the whole file", wholeFileTaken()],
		])("records that it is about %s", async (_scope, captured) => {
			const composer = await ShownComposer.show({ captured });
			await composer.write("half a thought");

			await composer.pauseTyping();

			expect(host.sent("save_draft")).toEqual([
				{
					path: "/repo",
					draft: draftOn(captured, "half a thought"),
				},
			]);
		});

		it("is given up once the composer is gone", async () => {
			const composer = await ShownComposer.show();
			await composer.write("typed, then closed");

			composer.leave();
			await composer.pauseTyping();

			expect(host.count("save_draft")).toBe(0);
		});
	});

	describe.each([
		{ action: "Cancel", command: "delete_draft" },
		{ action: "Add Comment", command: "add_thread" },
	] as const)(
		"$action while the draft is being saved",
		({ action, command }) => {
			it("waits for the save to finish", async () => {
				host.holdNextReply("save_draft");
				const composer = await ShownComposer.show();
				await composer.write("half a thought");
				await composer.pauseTyping();

				await press(action);

				expect(host.count(command)).toBe(0);
			});

			it("goes ahead once the save finished", async () => {
				const save = host.holdNextReply("save_draft");
				const composer = await ShownComposer.show();
				await composer.write("half a thought");
				await composer.pauseTyping();
				await press(action);

				save.release();
				await repliesShown();

				expect(host.count(command)).toBe(1);
			});
		},
	);

	it("keeps Cancel busy, not Add comment, while the draft is deleted", async () => {
		host.holdNextReply("delete_draft");
		const composer = await ShownComposer.show();
		await composer.write("never mind");

		await press("Cancel");

		expect(screen.getByRole("button", { name: "Cancel" })).toHaveAttribute(
			"aria-busy",
			"true",
		);
		expect(screen.getByRole("button", { name: "Add Comment" })).toBeDisabled();
	});
});
