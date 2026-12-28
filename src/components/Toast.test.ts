import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { describe, expect, it } from "vitest";

import { clockContext } from "../__tests__/helpers/clock-context.js";
import {
	clipFirstToast,
	slideInLastToast,
} from "../__tests__/helpers/laid-out-toasts.js";
import { recordReveals } from "../__tests__/helpers/reveal-recorder.js";
import {
	messagesShown,
	showToasts,
} from "../__tests__/helpers/shown-toasts.js";
import { showToast, toasts } from "../lib/toast.svelte.js";
import Toast from "./Toast.svelte";

describe(Toast, () => {
	it("takes a success down three seconds after it was shown", async () => {
		const scheduler = showToasts();
		showToast("Checked out feature", "success");
		await tick();

		scheduler.advanceBy(2_999);
		const before = messagesShown();
		scheduler.advanceBy(1);

		expect([before, messagesShown()]).toEqual([["Checked out feature"], []]);
	});

	it("keeps an error up until it is dismissed", async () => {
		const scheduler = showToasts();
		showToast("refused", "error");
		await tick();

		scheduler.flush();

		expect(messagesShown()).toEqual(["refused"]);
	});

	it("adds each notification to a live region that was there before it", async () => {
		showToasts();
		const notifications = screen.getByRole("log", { name: "Notifications" });
		const before = notifications.textContent;

		showToast("Checked out feature", "success");
		showToast("refused", "error");
		await tick();

		expect(before).toBe("");
		expect(
			within(notifications)
				.getAllByRole("button")
				.map((card) => card.textContent?.trim()),
		).toEqual(["Checked out feature", "refused"]);
	});

	it("adds no whitespace of its own around a message of several lines", () => {
		const said = "hook declined\nfatal: The pre-rebase hook refused to rebase.";
		showToast(said, "error");

		render(Toast, { context: clockContext() });

		expect(screen.getByText(/^hook declined/).textContent).toBe(said);
	});

	it("exposes the dismiss action as a focusable control named for the message", () => {
		showToast("Dismiss me", "success");
		render(Toast, { context: clockContext() });

		const dismiss = screen.getByRole("button", { name: "Dismiss me" });
		dismiss.focus();

		expect(document.activeElement).toBe(dismiss);
	});

	it.each(["success", "error"] as const)(
		"dismisses a %s toast when it is clicked",
		async (kind) => {
			showToast("Dismiss me", kind);
			render(Toast, { context: clockContext() });

			await fireEvent.click(screen.getByRole("button", { name: "Dismiss me" }));

			expect(
				toasts.items.find((t) => t.message === "Dismiss me"),
			).toBeUndefined();
		},
	);

	it.each([
		["success", ".lucide-circle-check"],
		["error", ".lucide-circle-alert"],
	] as const)("marks the %s kind with its own glyph", (kind, glyph) => {
		showToast("Marked", kind);
		render(Toast, { context: clockContext() });

		expect(
			screen.getByRole("button", { name: "Marked" }).querySelector(glyph),
		).toBeInTheDocument();
	});

	it("lets the pointer reach a toast while the stack passes it through", () => {
		showToast("Reach me", "success");
		render(Toast, { context: clockContext() });

		expect(
			screen.getByRole("button", { name: "Reach me" }).parentElement,
		).toHaveClass("pointer-events-auto");
	});

	it("offers no jump between notifications that fit while one slides in", async () => {
		showToast("Earlier", "error");
		showToast("Latest", "error");
		render(Toast, { context: clockContext() });

		await slideInLastToast();

		expect(
			screen.queryByRole("button", { name: /Notifications?$/ }),
		).not.toBeInTheDocument();
	});

	it("brings the clipped earlier notification into focus without dismissing it", async () => {
		showToast("Earlier", "error");
		showToast("Latest", "error");
		render(Toast, { context: clockContext() });
		const firstCard = await clipFirstToast();
		const revealed = recordReveals();

		await fireEvent.click(
			screen.getByRole("button", { name: "1 Earlier Notification" }),
		);

		expect(screen.getByRole("button", { name: "Earlier" })).toHaveFocus();
		expect(revealed).toEqual([firstCard]);
		expect(messagesShown()).toEqual(["Earlier", "Latest"]);
	});
});
