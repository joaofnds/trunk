import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CommandName } from "../lib/command-name.js";

const saved = vi.hoisted(() => new Map<string, unknown>());

vi.mock("@tauri-apps/api/core", () => ({
	invoke: (command: CommandName, args: { key: string; value?: unknown }) => {
		if (command === "prefs_set") saved.set(args.key, args.value);
		return Promise.resolve(saved.get(args.key) ?? null);
	},
}));

const { DiffPreferences } = await import("../lib/diff-preferences.svelte.js");
const { default: DiffSection } = await import("./DiffSection.svelte");

const LINE_CREDIT = "Show who changed the line you're on";

describe("DiffSection", () => {
	beforeEach(() => {
		saved.clear();
	});

	it("shows whether a chosen line names who last changed it", () => {
		const preferences = DiffPreferences.defaults();
		preferences.changeLineCredit(false);

		render(DiffSection, { props: { preferences } });

		expect(screen.getByRole("switch", { name: LINE_CREDIT })).not.toBeChecked();
	});

	it("turns the line credit off for every diff, and keeps it for the next launch", async () => {
		const preferences = DiffPreferences.defaults();
		render(DiffSection, { props: { preferences } });

		await fireEvent.click(screen.getByRole("switch", { name: LINE_CREDIT }));

		expect(preferences.lineCredit).toBe(false);
		await vi.waitFor(() => expect(saved.get("diff_line_credit")).toBe(false));
	});
});
