import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewSelection } from "../../__tests__/helpers/repo-view-selection.js";
import { getCommitDraft } from "../../lib/staging/commit-drafts.js";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
	host.seedUncommittedChanges();
});

function draftSummary(): HTMLElement {
	return screen.getByTestId("commit-form-subject");
}

async function writeSummary(text: string): Promise<void> {
	await fireEvent.input(draftSummary(), { target: { value: text } });
}

function rowMessage(): Promise<HTMLElement> {
	return screen.findByRole("button", { name: /edit commit summary/ });
}

async function pressRowMessage(): Promise<void> {
	await fireEvent.click(await rowMessage());
	await repliesShown();
}

describe("RepoView the message of the uncommitted changes", () => {
	it("reads as the draft while it is typed", async () => {
		await host.openRepository();

		await writeSummary("feat: live label");

		expect(await rowMessage()).toHaveTextContent("feat: live label");
	});

	it("leads from a selected commit to the draft's summary", async () => {
		await host.openRepository();
		await writeSummary("fix: draft");
		await host.show("first");

		await pressRowMessage();

		expect(draftSummary()).toHaveFocus();
		expect(draftSummary()).toHaveValue("fix: draft");
	});

	it("opens a collapsed detail pane before the summary takes the focus", async () => {
		const view = await host.openRepository({ detailPaneCollapsed: true });
		const reachableAtFocus: boolean[] = [];
		draftSummary().addEventListener("focus", () =>
			reachableAtFocus.push(draftSummary().closest("[inert]") === null),
		);

		await pressRowMessage();

		expect(view.panes.detailPane.collapsed).toBe(false);
		expect(reachableAtFocus).toEqual([true]);
	});

	it("shows its pencil while the draft's summary has the focus", async () => {
		await host.openRepository();

		await pressRowMessage();

		expect(screen.getByTestId("wip-edit-mark")).toHaveClass("text-accent");
	});

	it("keeps an amend being written across a look at a commit", async () => {
		host.seedResponse("get_head_commit_message", {
			oid: "head-oid",
			subject: "feat: as committed",
			body: null,
		});
		await host.openRepository();
		await fireEvent.click(await screen.findByRole("tab", { name: "Amend" }));
		await repliesShown();
		await writeSummary("feat: as amended");
		await host.show("first");

		await host.pressUncommittedChanges();

		expect(screen.getByRole("tab", { name: "Amend" })).toHaveAttribute(
			"aria-selected",
			"true",
		);
		expect(draftSummary()).toHaveValue("feat: as amended");
	});

	describe("typed just before the view closes", () => {
		it("is saved as the draft", async () => {
			const view = await host.openRepository();
			await writeSummary("feat: last words");

			view.unmount();
			await repliesShown();

			expect(await getCommitDraft("/repo")).toEqual({
				subject: "feat: last words",
				body: "",
			});
		});

		it("leaves no draft once cleared", async () => {
			const view = await host.openRepository();
			await writeSummary("feat: changed my mind");
			await writeSummary("");

			view.unmount();
			await repliesShown();

			expect(await getCommitDraft("/repo")).toBeNull();
		});
	});
});
