import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeMergeSides } from "../../__tests__/helpers/factories.js";
import {
	click,
	heading,
	output,
	typeOutput,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import MergeEditor from "./MergeEditor.svelte";

const SHOW_BASE = "Show merge base for conflict 1";
const WITH_BASE = { ...makeMergeSides(), base_oid: anObjectId("base-blob") };

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
	host.holds(WITH_BASE);
	host.seedResponse("get_merge_base", { scope: "file", text: "old line" });
});

function reader() {
	return within(screen.getByRole("dialog", { name: "Merge base · full file" }));
}

describe(MergeEditor, () => {
	it("reads the merge base only once it is asked for", async () => {
		await host.open();
		const before = host.count("get_merge_base");

		await press(SHOW_BASE);

		expect(before).toBe(0);
		expect(reader().getByRole("textbox")).toHaveValue("old line");
	});

	it("wraps the merge base as the diff settings say", async () => {
		host.seedResponse("get_merge_base", {
			scope: "conflict",
			text: "base text",
		});
		await host.open();
		await press("Toggle word wrap");

		await press(SHOW_BASE);

		expect(
			screen.getByRole("textbox", { name: "Merge base text" }),
		).toHaveAttribute("wrap", "soft");
	});

	it("keeps the draft when the reader closes", async () => {
		await host.open();
		await typeOutput("my draft");
		await press(SHOW_BASE);

		await click(reader().getByRole("button", { name: "Close" }));

		expect(output()).toHaveValue("my draft");
		expect(host.saved).toEqual([]);
	});

	it("saves nothing at Command-Return while the reader is open", async () => {
		await host.open();
		await click(heading("current"));
		await press(SHOW_BASE);

		await fireEvent.keyDown(reader().getByRole("textbox"), {
			key: "Enter",
			metaKey: true,
		});

		expect(host.saved).toEqual([]);
	});

	it("discards a base that arrives after the editor moved to another file", async () => {
		host.holdsFiles({ first: WITH_BASE, second: makeMergeSides() });
		const base = host.holdNextReply("get_merge_base");
		await host.open({ filePath: "first" });
		await press(SHOW_BASE);
		await host.showFile("second");

		base.release({ scope: "conflict", text: "stale" });
		await repliesShown();

		expect(screen.queryByRole("dialog")).toBeNull();
		expect(
			screen.queryByRole("button", { name: /Show merge base/ }),
		).toBeNull();
	});
});
