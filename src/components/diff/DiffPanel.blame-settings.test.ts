import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import DiffPanel from "../../__tests__/helpers/diff/controlled-diff-panel.svelte";
import {
	answerBlame,
	answerBlameSettings,
	BLAME,
	CREDIT,
	creditedCommitProps,
	mountOverTree,
	RUN,
} from "../../__tests__/helpers/diff/credited-diff.js";
import { diffPanelHost } from "../../__tests__/helpers/diff/diff-panel-host.js";
import { flushPrefs } from "../../__tests__/helpers/diff/shown-diff.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
	answerBlameSettings(host, "before");
	answerBlame(host, "Ana Lima");
});

describe(DiffPanel, () => {
	describe("once what the repository's blame is set to moves", () => {
		it("credits the reader's line again", async () => {
			const tree = mountOverTree(creditedCommitProps());
			await fireEvent.click(await screen.findByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			answerBlameSettings(host, "after");
			answerBlame(host, "Bo Chen");

			tree.writeElsewhere();

			expect(
				await screen.findByRole("button", { name: /line last .* Bo Chen/ }),
			).toBeInTheDocument();
		});

		it("credits the column again", async () => {
			const tree = mountOverTree(creditedCommitProps());
			await fireEvent.click(await screen.findByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });
			answerBlameSettings(host, "after");
			answerBlame(host, "Bo Chen");

			tree.writeElsewhere();

			const runs = await screen.findAllByRole("button", {
				name: /lines last .* Bo Chen/,
			});
			expect(runs).not.toHaveLength(0);
		});

		it("credits again once they can be read no more, so the blame says why", async () => {
			const tree = mountOverTree(creditedCommitProps());
			await fireEvent.click(await screen.findByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			const refusal = { code: "blame_error", message: "bad config" } as const;
			host.refuses("blame_settings", refusal);
			host.refuses("line_credits", refusal);

			tree.writeElsewhere();

			expect(
				await screen.findByRole("button", { name: /bad config/ }),
			).toBeInTheDocument();
		});
	});

	it("keeps the credit it read while a write leaves the settings alone", async () => {
		const tree = mountOverTree(creditedCommitProps());
		await fireEvent.click(await screen.findByText("const x = 2;"));
		await screen.findByRole("button", { name: CREDIT });
		await repliesShown();
		const read = host.sent("line_credits").length;

		tree.writeElsewhere();
		await flushPrefs();
		await repliesShown();

		expect(host.sent("blame_settings")).toHaveLength(2);
		expect(host.sent("line_credits")).toHaveLength(read);
	});

	it("reads no settings where nothing shows who changed a line", async () => {
		const diffPreferences = new DiffPreferences();
		diffPreferences.lineCredit.choose(false);
		const tree = mountOverTree(creditedCommitProps({ diffPreferences }));
		await flushPrefs();

		tree.writeElsewhere();
		await repliesShown();

		expect(host.sent("blame_settings")).toEqual([]);
	});
});
