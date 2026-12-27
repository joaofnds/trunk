import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	bodyLines,
	bodyShown,
	currentMatch,
	FIND,
	findNull,
	longBody,
	showBody,
} from "../../__tests__/helpers/commit/shown-body.js";
import { wrappedAt } from "../../__tests__/helpers/commit/wrapped-at.js";
import { reportWidthOf } from "../../__tests__/helpers/fake-resize-observer.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import { aCommitDetail } from "../../__tests__/helpers/shown-commit-detail.js";
import { fieldNamed, writeIn } from "../../__tests__/helpers/write-in.js";
import { LONGEST_WHOLE_BODY } from "../../lib/commit/commit-body-clamp.js";
import CommitDetail from "./CommitDetail.svelte";

describe(CommitDetail, () => {
	describe("the commit's message", () => {
		it.each(["fix: null check", "The parser met a null."])(
			"lets the reader select %j",
			async (text) => {
				await showBody("The parser met a null.");

				expect(screen.getByText(text)).toHaveAttribute("data-prose");
			},
		);

		it("has no body when the commit has none", async () => {
			await showBody(null);

			expect(bodyShown()).toEqual({});
		});
	});

	describe("a body its author's editor wrapped", () => {
		const sentence =
			"The parser read past the end of the buffer whenever a file held no newline at its end.";

		it("reads as the paragraph it is", async () => {
			await showBody(wrappedAt(72, sentence));

			expect(
				screen.getByText(sentence, { normalizer: (text) => text.trim() }),
			).toBeVisible();
		});

		it("is found by words the author's line break stood between", async () => {
			await showBody(wrappedAt(72, sentence));
			await press("Find in commit message");

			await writeIn(FIND, "held no newline");

			expect(currentMatch()).toHaveTextContent("held no newline");
		});
	});

	describe("a long body", () => {
		it("shows whole up to the limit", async () => {
			await showBody(bodyLines(LONGEST_WHOLE_BODY));

			expect(bodyShown()).toEqual({ clamped: "false" });
		});

		it("is cut past the limit, with the rest on offer", async () => {
			await showBody(longBody);

			expect(bodyShown()).toEqual({ clamped: "true", offers: "Show more" });
		});

		it("shows whole on Show more", async () => {
			await showBody(longBody);

			await press("Show more");

			expect(bodyShown()).toEqual({ clamped: "false", offers: "Show less" });
		});

		it("is cut again on Show less", async () => {
			recordReveals();
			await showBody(longBody);
			await press("Show more");

			await press("Show less");

			expect(bodyShown()).toEqual({ clamped: "true", offers: "Show more" });
		});

		it("is cut again once another commit opens", async () => {
			const pane = await showBody(longBody);
			await press("Show more");

			await pane.given({
				commitDetail: aCommitDetail({ oid: "othercommitoid", body: longBody }),
			});

			expect(bodyShown()).toEqual({ clamped: "true", offers: "Show more" });
		});

		it("is cut while one paragraph wraps past the limit, and no longer", async () => {
			const paragraph = "Review the queued changes. ".repeat(20).trim();
			const body = reportWidthOf(
				({ textContent }) => textContent === paragraph,
				600,
			);
			await showBody(paragraph);
			screen.getByText(paragraph).style.lineHeight = "18px";
			body.resize(176, 24 * 18);
			await repliesShown();
			const narrow = bodyShown();

			body.resize(600, 7 * 18);
			await repliesShown();

			expect(narrow).toEqual({ clamped: "true", offers: "Show more" });
			expect(bodyShown()).toEqual({ clamped: "false" });
		});
	});

	it("rings the message inside the edges it runs to while it holds the focus", async () => {
		await showBody("The parser met a null.");

		expect(screen.getByRole("region", { name: "Commit message" })).toHaveClass(
			"focus-visible:outline-2",
			"focus-visible:-outline-offset-2",
			"focus-visible:outline-accent",
		);
	});

	describe("finding text in the message", () => {
		it("counts the matches across the summary and the cut body", async () => {
			await findNull();

			expect(screen.getByText("1 of 2")).toBeVisible();
			expect(currentMatch()?.parentElement).toHaveTextContent(
				"fix: null check",
			);
		});

		it("opens the body around the match past its cut and brings it into view", async () => {
			const revealed = await findNull();

			await fireEvent.keyDown(fieldNamed(FIND), { key: "Enter" });

			expect(screen.getByText("2 of 2")).toBeVisible();
			expect(currentMatch()).toHaveTextContent("NULL");
			expect(revealed.at(-1)).toBe(currentMatch());
			expect(bodyShown()).toEqual({ clamped: "false" });
		});

		it("brings a match that is alone back into view on Enter", async () => {
			const revealed = recordReveals();
			await showBody("the only word");
			await press("Find in commit message");
			await writeIn(FIND, "only");
			const shown = revealed.length;

			await fireEvent.keyDown(fieldNamed(FIND), { key: "Enter" });

			expect(revealed.slice(shown)).toEqual([currentMatch()]);
		});

		it("cuts the body again and returns the focus to the message on Escape", async () => {
			await findNull();
			await fireEvent.keyDown(fieldNamed(FIND), { key: "Enter" });

			await fireEvent.keyDown(fieldNamed(FIND), { key: "Escape" });

			expect(currentMatch()).toBeNull();
			expect(bodyShown()).toEqual({ clamped: "true", offers: "Show more" });
			expect(
				screen.getByRole("region", { name: "Commit message" }),
			).toHaveFocus();
		});
	});
});
