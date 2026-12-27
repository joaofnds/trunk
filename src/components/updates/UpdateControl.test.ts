import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { describe, expect, it } from "vitest";
import {
	focusDetails,
	focusSomethingElse,
	idle,
	mountUpdateControl,
} from "../../__tests__/helpers/updates/shown-update-control.js";
import UpdateControl from "./UpdateControl.svelte";

describe(UpdateControl, () => {
	it.each([
		{ phase: "idle", label: "Check for updates", action: "check" },
		{
			phase: "available",
			label: "Download update 2.0.0",
			action: "download:2.0.0",
		},
		{
			phase: "ready",
			label: "Restart to update to 2.0.0",
			action: "confirm:2.0.0",
		},
	] as const)(
		"offers the $phase action directly",
		async ({ phase, label, action }) => {
			const { actions } = mountUpdateControl({
				...idle,
				phase,
				version: "2.0.0",
			});

			await fireEvent.click(screen.getByRole("button", { name: label }));

			expect(actions).toEqual([action]);
		},
	);
	it("opens the panel on keyboard focus without starting a download", async () => {
		const { actions } = mountUpdateControl({
			...idle,
			phase: "available",
			version: "2.0.0",
		});

		screen.getByRole("button", { name: "Download update 2.0.0" }).focus();
		await tick();

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
		expect(actions).toEqual([]);
	});
	it("gives the focus back on Escape without reopening the panel", async () => {
		mountUpdateControl({ ...idle, phase: "available", version: "2.0.0" });
		const trigger = screen.getByRole("button", {
			name: "Download update 2.0.0",
		});
		await focusDetails(trigger);

		await fireEvent.keyDown(
			screen.getByRole("link", { name: "Update details" }),
			{ key: "Escape" },
		);

		expect(trigger).toHaveFocus();
		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
	});
	it("leaves the focus where it is when a press elsewhere closes the panel", async () => {
		const view = mountUpdateControl();
		await view.rerender({ open: true });
		const focused = document.activeElement;

		await fireEvent.pointerDown(document.body);

		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
		expect(document.activeElement).toBe(focused);
	});
	it("returns focus to the update button when the panel closes", async () => {
		mountUpdateControl();
		const trigger = screen.getByRole("button", { name: "Check for updates" });
		await focusDetails(trigger);
		const close = screen.getByRole("button", { name: "Close" });
		close.focus();

		await fireEvent.click(close);

		expect(trigger).toHaveFocus();
		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
	});
	it("reveals ready guidance on hover even without release notes", async () => {
		mountUpdateControl({
			...idle,
			phase: "ready",
			version: "2.0.0",
			notes: null,
		});
		const focused = document.activeElement;

		await fireEvent.mouseEnter(
			screen.getByRole("button", { name: "Restart to update to 2.0.0" }),
		);

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
		expect(document.activeElement).toBe(focused);
	});
	it("keeps an explicitly opened panel visible while the pointer is elsewhere", async () => {
		const view = mountUpdateControl();
		await view.rerender({ open: true });

		await fireEvent.pointerMove(document.body);

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
	});
	it("keeps keyboard-focused actions visible when the pointer leaves", async () => {
		mountUpdateControl();
		const trigger = screen.getByRole("button", { name: "Check for updates" });
		await focusDetails(trigger);

		await fireEvent.pointerMove(document.body);

		expect(screen.getByRole("link", { name: "Update details" })).toHaveFocus();
	});
	it("keeps the focused trigger's panel visible after mouse leave", async () => {
		mountUpdateControl();
		const trigger = screen.getByRole("button", { name: "Check for updates" });
		trigger.focus();

		await fireEvent.mouseLeave(trigger, { relatedTarget: document.body });

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
	});
	it("keeps the hovered panel visible when focus moves elsewhere", async () => {
		mountUpdateControl();
		await fireEvent.mouseEnter(
			screen.getByRole("button", { name: "Check for updates" }),
		);

		focusSomethingElse();
		await tick();

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
	});
	it("keeps the hovered panel visible while focus is inside it", async () => {
		mountUpdateControl();
		await fireEvent.mouseEnter(
			screen.getByRole("button", { name: "Check for updates" }),
		);
		screen.getByRole("link", { name: "Update details" }).focus();
		await tick();

		await fireEvent.pointerMove(document.body);

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
	});
	it("hides the hovered panel when the pointer moves away", async () => {
		mountUpdateControl();
		await fireEvent.mouseEnter(
			screen.getByRole("button", { name: "Check for updates" }),
		);

		await fireEvent.pointerMove(document.body);

		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
	});
	it("hides the keyboard-focused panel when focus moves elsewhere", async () => {
		mountUpdateControl();
		screen.getByRole("button", { name: "Check for updates" }).focus();

		focusSomethingElse();
		await tick();

		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
	});
	it("hides the panel when focus leaves its actions for elsewhere", async () => {
		mountUpdateControl();
		const trigger = screen.getByRole("button", { name: "Check for updates" });
		await focusDetails(trigger);

		focusSomethingElse();
		await tick();

		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
	});
	it("hides the hovered panel when its Close is pressed", async () => {
		mountUpdateControl();
		await fireEvent.mouseEnter(
			screen.getByRole("button", { name: "Check for updates" }),
		);

		await fireEvent.click(screen.getByRole("button", { name: "Close" }));

		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
	});
	it("hides the hovered panel when its button is pressed", async () => {
		mountUpdateControl();
		const trigger = screen.getByRole("button", { name: "Check for updates" });
		await fireEvent.mouseEnter(trigger);

		await fireEvent.click(trigger);

		expect(screen.queryByRole("region", { name: "Trunk updates" })).toBeNull();
	});
	it("turns the app's spinner while it checks", () => {
		mountUpdateControl({ ...idle, phase: "checking" });

		expect(
			screen
				.getByRole("button", { name: "Checking for updates…" })
				.querySelector(".lucide-loader-circle"),
		).toHaveClass("animate-spin");
	});
	it("sweeps a ring as far as the download has come", () => {
		mountUpdateControl({
			...idle,
			phase: "downloading",
			downloaded: 40,
			total: 100,
		});

		const button = screen.getByRole("button", {
			name: "Downloading update: 40%",
		});

		expect(button.querySelector('[role="progressbar"]')).toHaveAttribute(
			"aria-valuenow",
			"40",
		);
	});

	it("turns the app's spinner while the download's size is unknown", () => {
		mountUpdateControl({
			...idle,
			phase: "downloading",
			downloaded: 40,
			total: null,
		});

		const button = screen.getByRole("button", {
			name: "Downloading update…",
		});

		expect(button.querySelector(".lucide-loader-circle")).toHaveClass(
			"animate-spin",
		);
	});

	it("opens cancellation controls during download", async () => {
		const { rerender, actions } = mountUpdateControl({
			...idle,
			phase: "downloading",
			downloaded: 40,
			total: 100,
		});
		await rerender({ busy: true });

		await fireEvent.click(
			screen.getByRole("button", { name: "Downloading update: 40%" }),
		);

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
		expect(actions).toEqual([]);
	});
	it("reopens the panel while a restart waits on earlier work", async () => {
		const view = mountUpdateControl({
			...idle,
			phase: "ready",
			version: "2.0.0",
		});
		await view.rerender({ busy: true, waiting: true });

		await fireEvent.click(
			screen.getByRole("button", { name: "Waiting to restart…" }),
		);

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
		expect(view.actions).toEqual([]);
	});
	it("keeps the preparation panel visible on Escape", async () => {
		const view = mountUpdateControl({
			...idle,
			phase: "ready",
			version: "2.0.0",
		});
		await view.rerender({ open: true, frozen: true });

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
		expect(
			screen.getByRole("button", { name: "Restart to update to 2.0.0" }),
		).toBeDisabled();
	});
});
