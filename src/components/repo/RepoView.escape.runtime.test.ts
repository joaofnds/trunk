import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeFile, makeMergeSides } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	pressKey,
	RepoViewSelection,
} from "../../__tests__/helpers/repo/repo-view-selection.js";
import { fieldNamed, writeIn } from "../../__tests__/helpers/write-in.js";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

async function pressEscapeIn(field: HTMLElement): Promise<void> {
	field.focus();
	await fireEvent.keyDown(field, { key: "Escape" });
	await repliesShown();
}

describe("RepoView on Escape", () => {
	it("deselects the selected commit", async () => {
		await host.openOn("first");

		await pressKey("Escape");
		await repliesShown();

		expect(host.selection).toEqual({ row: null, details: null });
	});

	it("closes the commit's open file and keeps the commit selected", async () => {
		await host.openRepository();
		await host.openFileOf("first");

		await pressKey("Escape");
		await repliesShown();

		expect(screen.queryByText("first file content")).not.toBeInTheDocument();
		expect(host.selection.row).toBe("first");
	});

	it("leaves the selected commit to a text field that has the focus", async () => {
		host.seedBranch();
		await host.openOn("first");
		await press("Create new branch");

		await pressEscapeIn(
			screen.getByRole("textbox", { name: "New branch name" }),
		);

		expect(host.selection.row).toBe("first");
	});

	it("keeps a conflict resolution being typed in the merge editor", async () => {
		host.seedStatus({ conflicted: [makeFile("README.md", "Conflicted")] });
		host.seedResponse("get_merge_sides", makeMergeSides());
		await host.openRepository();
		await fireEvent.click(await screen.findByText("README.md"));
		await screen.findByRole("textbox", { name: "Merge output" });
		await writeIn("Merge output", "resolved\n");

		await pressEscapeIn(fieldNamed("Merge output"));

		expect(fieldNamed("Merge output")).toHaveValue("resolved\n");
	});
});
