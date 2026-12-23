import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import SearchBar from "../../components/SearchBar.svelte";

/** The commit search bar with nothing written in it, and what it asked for. */
export function showSearchBar(
	props: Partial<ComponentProps<typeof SearchBar>> = {},
): readonly string[] {
	const asked: string[] = [];
	render(SearchBar, {
		props: {
			query: "",
			currentIndex: 0,
			totalMatches: 0,
			searching: false,
			onquerychange: (query) => asked.push(`search ${query}`),
			onnext: () => asked.push("next"),
			onprev: () => asked.push("previous"),
			onclose: () => asked.push("close"),
			...props,
		},
	});

	return asked;
}

export function searchField(): HTMLElement {
	return screen.getByPlaceholderText(/Search commits/);
}

/** The bar around the field. */
export function searchBar(): Element {
	const bar = searchField().closest("search");
	if (!bar) throw new Error("the field sits in no search bar");

	return bar;
}
