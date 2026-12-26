import { screen } from "@testing-library/svelte";

export function commitGroup(shortOid: string): HTMLElement {
	return screen.getByRole("listitem", { name: `Commit ${shortOid}` });
}

export function namesOf(elements: readonly HTMLElement[]): (string | null)[] {
	return elements.map((element) => element.getAttribute("aria-label"));
}

export function commitsShown(): (string | null)[] {
	return namesOf(screen.queryAllByRole("listitem", { name: /^Commit / }));
}
