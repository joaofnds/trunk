import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import TabPicker from "./TabPicker.svelte";

beforeEach(() => {
	stubLayout({
		height: 240,
		measure: (el) =>
			el.matches(".finder-row-probe") ? { height: 30 } : undefined,
	});
});

afterEach(restoreLayout);

async function openPicker() {
	const activated: string[] = [];
	render(TabPicker, {
		props: {
			activeTabId: "personal",
			tabs: [
				{
					id: "personal",
					repoName: "api",
					repoPath: "/home/api",
					dirty: false,
				},
				{ id: "work", repoName: "api", repoPath: "/team/api", dirty: true },
				{
					id: "web",
					repoName: "frontend",
					repoPath: "/team/frontend",
					dirty: false,
				},
				{ id: "blank", repoName: "", repoPath: null, dirty: false },
			],
			groups: [
				{
					id: "client",
					name: "RunSmith",
					folded: true,
					color: 4,
					members: ["work", "web"],
				},
			],
			onactivate: (id) => activated.push(id),
		},
	});
	await fireEvent.click(screen.getByRole("button", { name: "Search tabs" }));
	return { activated, field: screen.getByRole("combobox") };
}

describe("TabPicker", () => {
	it("opens on slash outside an editable field", async () => {
		render(TabPicker, {
			props: { tabs: [], groups: [], activeTabId: "", onactivate: () => {} },
		});

		await fireEvent.keyDown(document.body, { key: "/" });

		expect(screen.getByRole("combobox", { name: "Search tabs" })).toHaveFocus();
	});

	it("finds the tabs in a folded group by name and activates one from the keyboard", async () => {
		const { activated, field } = await openPicker();
		expect(field).toHaveFocus();

		await fireEvent.input(field, { target: { value: "runsmith" } });
		expect(screen.getAllByRole("option")).toHaveLength(2);
		await fireEvent.keyDown(field, { key: "ArrowDown" });
		await fireEvent.keyDown(field, { key: "Enter" });

		expect(activated).toEqual(["web"]);
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("distinguishes same-name repositories by their folders and marks changes and the active tab", async () => {
		const { activated, field } = await openPicker();

		await fireEvent.input(field, { target: { value: "api" } });

		const current = screen.getByRole("option", { name: /api.*current tab/i });
		expect(within(current).getByText("/home")).toBeInTheDocument();
		const other = screen.getByRole("option", {
			name: /api.*uncommitted changes/i,
		});
		expect(within(other).getByText("/team")).toBeInTheDocument();
		await fireEvent.click(other);
		expect(activated).toEqual(["work"]);
	});

	it("keeps the active tab on an empty search result and on dismissal", async () => {
		const { activated, field } = await openPicker();

		await fireEvent.input(field, { target: { value: "missing" } });
		await fireEvent.keyDown(field, { key: "Enter" });
		expect(screen.getByRole("status")).toHaveTextContent("No matching tabs");
		await fireEvent.keyDown(field, { key: "Escape" });

		expect(activated).toEqual([]);
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("includes a new tab without an open repository", async () => {
		const { activated } = await openPicker();

		await fireEvent.click(screen.getByRole("option", { name: /New Tab/ }));

		expect(activated).toEqual(["blank"]);
	});

	it("starts with all tabs again after closing the picker by pointer", async () => {
		const { field } = await openPicker();
		await fireEvent.input(field, { target: { value: "frontend" } });

		await fireEvent.click(screen.getByRole("button", { name: "Close" }));
		await fireEvent.click(screen.getByRole("button", { name: "Search tabs" }));

		expect(screen.getByRole("combobox")).toHaveValue("");
		expect(screen.getAllByRole("option")).toHaveLength(4);
	});
});
