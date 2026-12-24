import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { anUpdatePermit } from "../../__tests__/helpers/update-permit.js";
import { setUpdateFrozen } from "../update-freeze.js";
import {
	clearCommitDraft,
	flushCommitDraftForUpdate,
	getCommitDraft,
	setCommitDraft,
} from "./commit-drafts.js";

const first = { subject: "first draft", body: "one" };
const second = { subject: "second draft", body: "two" };

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("commit drafts", () => {
	it("hold none for a repository where none was written", async () => {
		expect(await getCommitDraft("/first")).toBeNull();
	});

	it("keep each repository's own", async () => {
		await setCommitDraft("/first", first);
		await setCommitDraft("/second", second);

		expect(await getCommitDraft("/first")).toEqual(first);
		expect(await getCommitDraft("/second")).toEqual(second);
	});

	it("keep both of two saved together", async () => {
		const write = preferences.holdNextWrite();
		const saves = [
			setCommitDraft("/first", first),
			setCommitDraft("/second", second),
		];

		write.release();
		await Promise.all(saves);

		expect(preferences.saved.get("commit_drafts")).toEqual({
			"/first": first,
			"/second": second,
		});
	});

	it("clear one repository's and leave the rest", async () => {
		await setCommitDraft("/first", first);
		await setCommitDraft("/second", second);

		await clearCommitDraft("/first");

		expect(preferences.saved.get("commit_drafts")).toEqual({
			"/second": second,
		});
	});

	it("write nothing to clear one that is not there", async () => {
		await clearCommitDraft("/first");

		expect(preferences.calls).toEqual([
			{ command: "prefs_get", permit: undefined },
		]);
	});
});

describe("flushCommitDraftForUpdate", () => {
	beforeEach(() => {
		setUpdateFrozen(true);
		onTestFinished(() => setUpdateFrozen(false));
	});

	it("reads and writes with the update's permit", async () => {
		await flushCommitDraftForUpdate("/first", first, anUpdatePermit("permit"));

		expect(preferences.calls).toEqual([
			{ command: "prefs_get", permit: "permit" },
			{ command: "prefs_set", permit: "permit" },
		]);
		expect(preferences.saved.get("commit_drafts")).toEqual({ "/first": first });
	});

	it("clears a draft the user emptied", async () => {
		preferences.saved.set("commit_drafts", {
			"/first": first,
			"/second": second,
		});

		await flushCommitDraftForUpdate(
			"/first",
			{ subject: "", body: "" },
			anUpdatePermit("permit"),
		);

		expect(preferences.saved.get("commit_drafts")).toEqual({
			"/second": second,
		});
	});

	it("fails when the draft cannot be saved", async () => {
		preferences.failNextWriteTo("commit_drafts");

		await expect(
			flushCommitDraftForUpdate("/first", first, anUpdatePermit("permit")),
		).rejects.toMatchObject({ code: "io_error", message: "disk full" });
	});
});
