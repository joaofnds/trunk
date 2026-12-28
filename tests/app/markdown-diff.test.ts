import { afterEach, describe, expect, it } from "vitest";
import { showRenderedDoc } from "./drivers/rendered-doc.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor, waitForSome } from "./harness/wait.js";
import { editedDoc } from "./histories/edited-doc.js";
import { EDITED_MARKDOWN } from "./histories/two-markdown-commits.js";

describe("the rendered markdown diff", () => {
	afterEach(teardown);

	it("renders the changed paragraphs on the sides the plain diff shows", async () => {
		const app = await setup({ repo: EDITED_MARKDOWN });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitFor("the plain diff of doc.md", () =>
			app.staging.addedLines().includes("fresh paragraph"),
		);
		expect(app.staging.removedLines()).toContain("doomed paragraph");

		await app.diffPane.showRendered();

		await expect(
			waitForSome("the green rendered block", () =>
				app.diffPane.renderedAdded(),
			),
		).resolves.toEqual(["fresh paragraph"]);
		expect(app.diffPane.renderedRemoved()).toEqual(["doomed paragraph"]);
	});

	it("marks a clause removed from a bullet inside the item, with no wash", async () => {
		const app = await setup({
			repo: editedDoc({
				before:
					"- On conflict, the specific rule governs. The repo's own file wins over this skill. A language file wins over this core file.\n- Resolve conflicts out loud.",
				after:
					"- On conflict, the specific rule governs. A language file wins over this core file.\n- Resolve conflicts out loud.",
			}),
		});
		await showRenderedDoc(app);

		const marks = await waitForSome("the del word mark", () =>
			app.diffPane.renderedWordDeleted(),
		);

		expect(marks.join(" ")).toContain("repo's own file wins over this skill");
		expect(
			app.diffPane.renderedWashed().length,
			"no block keeps the full wash",
		).toBe(0);
	});

	it("shows the one item of a list whose only edit is markup as it was and as it is", async () => {
		const doc = (emphasis: string) =>
			[
				"1. plain step one",
				"2. plain step two",
				`3. compare against ${emphasis}the stored baseline${emphasis} first`,
			].join("\n");
		const app = await setup({
			repo: editedDoc({ before: doc("**"), after: doc("") }),
		});
		await showRenderedDoc(app);

		const items = await waitForSome("the rendered list", () =>
			app.diffPane.renderedListItems(),
		);

		const edited = "compare against the stored baseline first";
		expect(items).toEqual(["plain step one", "plain step two", edited, edited]);
		expect(app.diffPane.renderedRemoved()).toEqual([edited]);
		expect(app.diffPane.renderedAdded()).toEqual([edited]);
		expect(app.diffPane.renderedWordDeleted()).toEqual([]);
		expect(app.diffPane.renderedWordAdded()).toEqual([]);
	});

	it("points at the one line of a code block that changed", async () => {
		const doc = (count: string) =>
			["```", "install the tools", `retry ${count} times`, "done", "```"].join(
				"\n",
			);
		const app = await setup({
			repo: editedDoc({ before: doc("two"), after: doc("five") }),
		});
		await showRenderedDoc(app);

		await expect(
			waitForSome("the tinted line", () => app.diffPane.renderedAdded()),
		).resolves.toEqual(["retry five times"]);
		expect(app.diffPane.renderedRemoved()).toEqual(["retry two times"]);
		expect(app.diffPane.renderedWordDeleted()).toEqual(["two"]);
		expect(app.diffPane.renderedWordAdded()).toEqual(["five"]);
	});

	it("says a rewrapped paragraph renders identically", async () => {
		const app = await setup({
			repo: editedDoc({
				before:
					"State a finding as fact. No headline in front of it,\nand no account of how or when you found it.",
				after:
					"State a finding as fact. No headline in\nfront of it, and no account of how or when\nyou found it.",
			}),
		});
		await showRenderedDoc(app);

		await expect(
			waitForSome("the reflow note", () => app.diffPane.renderedBlockNotes()),
		).resolves.toEqual(["Reflowed but renders identically"]);
	});

	it("shows one merged copy per changed list, with no style to choose", async () => {
		const app = await setup({
			repo: editedDoc({
				before: "- keep one\n- old third here\n- keep two",
				after: "- keep one\n- new third here\n- keep two",
			}),
		});
		await showRenderedDoc(app);

		const dels = await waitForSome("the merged del mark", () =>
			app.diffPane.renderedWordDeleted(),
		);
		expect(dels).toEqual(["old"]);
		expect(app.diffPane.renderedWordAdded()).toEqual(["new"]);
		expect(app.diffPane.renderedRemoved()).toEqual([]);
		expect(app.diffPane.renderedAdded()).toEqual([]);
	});
});
