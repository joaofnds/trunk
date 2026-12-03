import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	_resetToasts,
	clearErrorsSaying,
	clearErrorToasts,
	showToast,
	toasts,
} from "./toast.svelte.js";

describe("toast store", () => {
	beforeEach(() => {
		_resetToasts();
		vi.useFakeTimers();
	});

	afterEach(() => {
		vi.useRealTimers();
	});

	// Test A: showToast adds an item with correct message and kind
	it("showToast adds an item with message and kind=success", () => {
		showToast("hello", "success");
		const items = toasts.items;
		expect(items.length).toBeGreaterThanOrEqual(1);
		const found = items.find(
			(t) => t.message === "hello" && t.kind === "success",
		);
		expect(found).toBeDefined();
	});

	// Test B: showToast assigns unique incrementing ids
	it("showToast assigns unique incrementing ids to each toast", () => {
		showToast("first", "success");
		showToast("second", "success");
		const items = toasts.items;
		const ids = items.map((t) => t.id);
		const uniqueIds = new Set(ids);
		expect(uniqueIds.size).toBe(ids.length);
	});

	// Test C: after two showToast calls, items has length 2
	it("after two showToast calls, items has length 2", () => {
		showToast("msg1", "success");
		showToast("msg2", "success");
		expect(toasts.items).toHaveLength(2);
	});

	// Test D: after configured duration elapses, toast is removed
	it("toast is removed after duration elapses", () => {
		showToast("temporary", "success", 3000);
		expect(toasts.items.find((t) => t.message === "temporary")).toBeDefined();

		vi.advanceTimersByTime(3000);

		expect(toasts.items.find((t) => t.message === "temporary")).toBeUndefined();
	});

	it("a dismissal pending from before a reset does not remove a later toast", () => {
		showToast("stale", "success", 3000);
		vi.advanceTimersByTime(2999);

		_resetToasts();
		showToast("live", "success", 3000);
		vi.advanceTimersByTime(1);

		expect(toasts.items.map((t) => t.message)).toEqual(["live"]);
	});

	it("keeps an error toast until it is dismissed", () => {
		showToast("refused", "error");

		vi.runAllTimers();

		expect(toasts.items.map((t) => t.message)).toEqual(["refused"]);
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

	// Test E: showToast with kind='error' adds item with kind='error'
	it("showToast('err', 'error') adds an item with kind='error'", () => {
		showToast("err", "error");
		const found = toasts.items.find(
			(t) => t.message === "err" && t.kind === "error",
		);
		expect(found).toBeDefined();
	});
});
