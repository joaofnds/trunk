import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import type { GroupState } from "../../lib/ref-visibility.js";
import RemoteGroup from "./RemoteGroup.svelte";
import "../../__tests__/helpers/tauri-mock";

function renderGroup(groupState: GroupState, filtered = false) {
	render(RemoteGroup, {
		props: {
			name: "origin",
			filtered,
			groupState,
			ontogglevisibility: () => {},
			children: createRawSnippet(() => ({
				render: () => "<p>its branches</p>",
			})),
		},
	});
}

describe("RemoteGroup", () => {
	it("heads its branches with the remote's name", () => {
		renderGroup("none");

		expect(screen.getByTestId("remote-group-subheader")).toHaveTextContent(
			"origin",
		);
		expect(screen.getByText("its branches")).toBeInTheDocument();
	});

	it.each<[GroupState, string]>([
		["none", "Hide all origin branches"],
		["some", "Hide all origin branches"],
		["all", "Show all origin branches"],
	])("offers, with %s of it hidden, to %s", (groupState, label) => {
		renderGroup(groupState);

		expect(screen.getByRole("button", { name: label })).toBeInTheDocument();
	});

	it("offers to hide only the matching branches under a search", () => {
		renderGroup("none", true);

		expect(
			screen.getByRole("button", { name: "Hide matching origin branches" }),
		).toBeInTheDocument();
	});

	// WCAG 2.2 SC 2.5.8 asks for a 24x24 CSS px target. The icon stays 12px; only the
	// button's hit area grows to meet it. jsdom lays nothing out, so this pins the declared
	// minimum rather than a measured box; see BranchRow.test.ts for the note in full.
	it("declares a 24x24 minimum on the toggle, in a header that fits it", () => {
		renderGroup("some");

		expect(screen.getByRole("button")).toHaveClass(
			"min-w-target",
			"min-h-target",
		);
		expect(screen.getByTestId("remote-group-subheader")).toHaveClass("h-bar");
	});
});
