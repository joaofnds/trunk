import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import SearchBar from "../../components/SearchBar.svelte";
import type { Finder } from "../../lib/finder.js";

interface Standing
	extends Partial<Pick<Finder, "text" | "index" | "total" | "searching">> {
	readonly placement?: ComponentProps<typeof SearchBar>["placement"];
}

export function showSearchBar({
	placement = "floating",
	...standing
}: Standing = {}): readonly string[] {
	const asked: string[] = [];
	const finder: Finder = {
		text: "",
		index: 0,
		total: 0,
		searching: false,
		...standing,
		lookFor: (text) => asked.push(`search ${text}`),
		step: (by) => asked.push(by === 1 ? "next" : "previous"),
	};
	render(SearchBar, {
		props: {
			finder,
			placeholder: "Search commits…",
			placement,
			onclose: () => asked.push("close"),
		},
	});

	return asked;
}

export function searchField(): HTMLElement {
	return screen.getByPlaceholderText(/Search commits/);
}

export function searchBar(): Element {
	const bar = searchField().closest("search");
	if (!bar) throw new Error("the field sits in no search bar");

	return bar;
}
