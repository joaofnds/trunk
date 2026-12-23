import { beforeEach, describe, expect, it } from "vitest";
import {
	_resetToasts,
	clearErrorsSaying,
	clearErrorToasts,
	showToast,
	toasts,
} from "./toast.svelte.js";

describe("toast store", () => {
	beforeEach(_resetToasts);

	it("showToast adds an item with message and kind=success", () => {
		showToast("hello", "success");
		const items = toasts.items;
		expect(items.length).toBeGreaterThanOrEqual(1);
		const found = items.find(
			(t) => t.message === "hello" && t.kind === "success",
		);
		expect(found).toBeDefined();
	});

	it("showToast assigns unique incrementing ids to each toast", () => {
		showToast("first", "success");
		showToast("second", "success");
		const items = toasts.items;
		const ids = items.map((t) => t.id);
		const uniqueIds = new Set(ids);
		expect(uniqueIds.size).toBe(ids.length);
	});

	it("after two showToast calls, items has length 2", () => {
		showToast("msg1", "success");
		showToast("msg2", "success");
		expect(toasts.items).toHaveLength(2);
	});

	it("shows an error that is already on screen once", () => {
		showToast("refused", "error");

		showToast("refused", "error");

		expect(toasts.items.map((t) => t.message)).toEqual(["refused"]);
	});

	it("shows a second, different error beside the first", () => {
		showToast("first refusal", "error");

		showToast("second refusal", "error");

		expect(toasts.items.map((t) => t.message)).toEqual([
			"first refusal",
			"second refusal",
		]);
	});

	it("clears the errors on screen when a later action succeeds", () => {
		showToast("Your uncommitted changes conflict", "error");

		showToast("Checked out feature", "success");

		expect(toasts.items.map((t) => t.message)).toEqual(["Checked out feature"]);
	});

	it("clears the errors on screen for an action that succeeds without a toast", () => {
		showToast("Stash created", "success");
		showToast("Commit failed: hook refused", "error");

		clearErrorToasts();

		expect(toasts.items.map((t) => t.message)).toEqual(["Stash created"]);
	});

	it("clears the errors that give a reason that no longer holds, and keeps the others", () => {
		showToast("Not connected to delta.", "error");
		showToast(
			"Failed to load review comments: Not connected to delta.",
			"error",
		);
		showToast("Commit failed: hook refused", "error");

		clearErrorsSaying("Not connected to delta.");

		expect(toasts.items.map((t) => t.message)).toEqual([
			"Commit failed: hook refused",
		]);
	});

	it("keeps a success that says what a cleared error said", () => {
		showToast("Copied: Not connected to delta.", "success");

		clearErrorsSaying("Not connected to delta.");

		expect(toasts.items.map((t) => t.message)).toEqual([
			"Copied: Not connected to delta.",
		]);
	});

	it("drops the oldest error when a fourth arrives", () => {
		for (const message of ["one", "two", "three"]) showToast(message, "error");

		showToast("four", "error");

		expect(toasts.items.map((t) => t.message)).toEqual([
			"two",
			"three",
			"four",
		]);
	});

	it("shows a message with the characters that would change its layout replaced", () => {
		showToast(
			"Branch 'x\u202Eniam\u202C\u2028main\u2029\u001B' is already gone",
			"error",
		);

		expect(toasts.items.map((t) => t.message)).toEqual([
			"Branch 'x\uFFFDniam\uFFFD\uFFFDmain\uFFFD\uFFFD' is already gone",
		]);
	});

	it("keeps the line breaks and tabs a message carries", () => {
		const message = "would be overwritten by checkout:\n\tsrc/a.ts\r\nAborting";

		showToast(message, "error");

		expect(toasts.items.map((t) => t.message)).toEqual([message]);
	});

	it("showToast('err', 'error') adds an item with kind='error'", () => {
		showToast("err", "error");
		const found = toasts.items.find(
			(t) => t.message === "err" && t.kind === "error",
		);
		expect(found).toBeDefined();
	});
});
